use ml_kem::ml_kem_768::{Ciphertext, DecapsulationKey, EncapsulationKey};
use ml_kem::{Decapsulate, Key, KeyExport, Seed, B32};
use rustls::crypto::{
    ring, ActiveKeyExchange, CompletedKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup,
};
use rustls::ffdhe_groups::FfdheGroup;
use rustls::{Error, NamedGroup, PeerMisbehaved, ProtocolVersion};

const CIPHERTEXT_BYTES: usize = 1_088;
const ENCAPSULATION_KEY_BYTES: usize = 1_184;

pub fn provider() -> CryptoProvider {
    let mut provider = ring::default_provider();
    provider.kx_groups.insert(0, &X25519MlKem768);
    provider
}

#[derive(Debug)]
struct X25519MlKem768;

impl SupportedKxGroup for X25519MlKem768 {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let mut seed = Seed::default();
        ring::default_provider().secure_random.fill(&mut seed)?;
        let quantum = DecapsulationKey::from_seed(seed);
        let classical = ring::kx_group::X25519.start()?;
        let share = [
            quantum.encapsulation_key().to_bytes().as_slice(),
            classical.pub_key(),
        ]
        .concat();
        Ok(Box::new(Started {
            quantum,
            classical,
            share,
        }))
    }

    fn start_and_complete(&self, peer: &[u8]) -> Result<CompletedKeyExchange, Error> {
        let (quantum_share, classical_share) = peer
            .split_at_checked(ENCAPSULATION_KEY_BYTES)
            .ok_or(PeerMisbehaved::InvalidKeyShare)?;
        let quantum = Key::<EncapsulationKey>::try_from(quantum_share)
            .ok()
            .and_then(|key| EncapsulationKey::new(&key).ok())
            .ok_or(PeerMisbehaved::InvalidKeyShare)?;
        let mut drawn = B32::default();
        ring::default_provider().secure_random.fill(&mut drawn)?;
        let (sealed, quantum) = quantum.encapsulate_deterministic(&drawn);
        let classical = ring::kx_group::X25519.start_and_complete(classical_share)?;
        Ok(CompletedKeyExchange {
            group: self.name(),
            pub_key: [sealed.as_slice(), &classical.pub_key].concat(),
            secret: [quantum.as_slice(), classical.secret.secret_bytes()]
                .concat()
                .into(),
        })
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        None
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }

    fn usable_for_version(&self, version: ProtocolVersion) -> bool {
        version == ProtocolVersion::TLSv1_3
    }
}

struct Started {
    quantum: DecapsulationKey,
    classical: Box<dyn ActiveKeyExchange>,
    share: Vec<u8>,
}

impl ActiveKeyExchange for Started {
    fn complete(self: Box<Self>, peer: &[u8]) -> Result<SharedSecret, Error> {
        let (sealed, classical_share) = peer
            .split_at_checked(CIPHERTEXT_BYTES)
            .ok_or(PeerMisbehaved::InvalidKeyShare)?;
        let sealed = Ciphertext::try_from(sealed).map_err(|_| PeerMisbehaved::InvalidKeyShare)?;
        let classical = self.classical.complete(classical_share)?;
        let quantum = self.quantum.decapsulate(&sealed);
        Ok([quantum.as_slice(), classical.secret_bytes()]
            .concat()
            .into())
    }

    fn hybrid_component(&self) -> Option<(NamedGroup, &[u8])> {
        Some((self.classical.group(), self.classical.pub_key()))
    }

    fn complete_hybrid_component(self: Box<Self>, peer: &[u8]) -> Result<SharedSecret, Error> {
        self.classical.complete(peer)
    }

    fn pub_key(&self) -> &[u8] {
        &self.share
    }

    fn ffdhe_group(&self) -> Option<FfdheGroup<'static>> {
        None
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ml_kem::Encapsulate;

    fn answer_to(share: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let (quantum_share, classical_share) = share.split_at(ENCAPSULATION_KEY_BYTES);
        let key = Key::<EncapsulationKey>::try_from(quantum_share).unwrap();
        let (sealed, quantum) = EncapsulationKey::new(&key).unwrap().encapsulate();
        let classical = ring::kx_group::X25519
            .start_and_complete(classical_share)
            .unwrap();
        (
            [sealed.as_slice(), &classical.pub_key].concat(),
            [quantum.as_slice(), classical.secret.secret_bytes()].concat(),
        )
    }

    #[test]
    fn it_should_agree_on_a_secret_with_the_server() {
        let started = X25519MlKem768.start().unwrap();
        let (answer, secret) = answer_to(started.pub_key());
        assert_eq!(started.complete(&answer).unwrap().secret_bytes(), secret);
    }

    #[test]
    fn it_should_agree_on_a_secret_with_a_client() {
        let started = X25519MlKem768.start().unwrap();
        let answer = X25519MlKem768
            .start_and_complete(started.pub_key())
            .unwrap();
        let secret = started.complete(&answer.pub_key).unwrap();
        assert_eq!(secret.secret_bytes(), answer.secret.secret_bytes());
    }

    #[test]
    fn it_should_refuse_a_client_without_the_quantum_half() {
        assert!(X25519MlKem768.start_and_complete(&[9; 32]).is_err());
    }

    #[test]
    fn it_should_refuse_an_answer_that_is_cut_short() {
        let started = X25519MlKem768.start().unwrap();
        let (answer, _) = answer_to(started.pub_key());
        assert!(started.complete(&answer[..answer.len() - 1]).is_err());
    }

    #[test]
    fn it_should_refuse_an_answer_without_the_quantum_half() {
        let started = X25519MlKem768.start().unwrap();
        assert!(started.complete(&[9; 32]).is_err());
    }

    #[test]
    fn it_should_offer_the_quantum_safe_exchange_first() {
        assert_eq!(provider().kx_groups[0].name(), NamedGroup::X25519MLKEM768);
    }

    #[test]
    fn it_should_still_speak_with_a_server_that_only_knows_x25519() {
        let started = X25519MlKem768.start().unwrap();
        let (_, classical_share) = started.hybrid_component().unwrap();
        let server = ring::kx_group::X25519
            .start_and_complete(classical_share)
            .unwrap();
        let secret = started.complete_hybrid_component(&server.pub_key).unwrap();
        assert_eq!(secret.secret_bytes(), server.secret.secret_bytes());
    }
}
