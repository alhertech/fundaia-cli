# Changelog

El de la línea de órdenes, separado del `CHANGELOG.md` de la raíz porque el crate se publica en vez
de desplegarse: la plataforma sale entera de un commit y `fundaia` lo hace cuando alguien
ejecuta `cargo install`, o cuando el binario se actualiza solo. Son dos calendarios y dos números.

Este archivo **viaja dentro del binario** (`include_str!`), que es lo que hace que `fundaia
changelog` conteste sin red y sin credenciales. Así contesta igual en un avión que en un servidor sin
salida a internet.

El encabezado `## Unreleased` lo estampa `.githooks/post-commit` con el número que acaba de calcular,
igual que hace con el de la raíz. Las entradas las escribe una persona: una lista de asuntos de
commits es el `git log` con pasos de más.

**Las entradas anteriores a v0.19.0 son una reconstrucción**, escrita el 13 de agosto de 2026 a
partir de las etiquetas `cli-v*` y de los commits que tocaron `cli/`. Hasta ese día nadie escribía
esto, que es la razón de que exista el archivo.

## Unreleased

## v0.108.0 2026-12-26

- **`platform-status maintenance edit` corrige el texto de un mantenimiento anunciado** sin cancelarlo ni mover sus horas. Es
  para quien administra la instancia.
- **`platform-status` admite el texto en inglés** de un incidente, de sus novedades y de un mantenimiento, con
  `--english-title` y `--english-message`.

## v0.107.0 2026-12-26

- **`variables import` lee los valores de varias líneas entre comillas** y avisa si unas comillas no se cierran, en vez de
  guardar el valor a medias.
- **`variables seal`, `variables unset`, `cancel`, `logs --deployment` y `security scan --wait` salen con el código que
  dice la guía**, para que un script sepa qué ha pasado.

## v0.106.3 2026-12-25

- **`monitors add` y `monitors edit` toman la dirección con `--endpoint`.** `--url` es siempre la instancia, y si la pones en
  su sitio la CLI te avisa antes de conectarse. Hasta ahora esa dirección se tomaba por la instancia: si usaste `monitors add
  --url` o `webhook add` con `--token` o `FUNDAIA_TOKEN`, ese token llegó a la dirección que escribiste. Revócalo y crea otro.
- **`digest send` dice si no se puede enviar** cuando la instancia no tiene correo configurado.

## v0.106.0 2026-12-25

- **Más rápida y pensada para agentes.** Los comandos sobre un servicio esperan menos: `logs` pasa de un segundo a menos de
  medio.
- **`diagnose --evidence` lo cuenta todo de una vez.** Trae el diagnóstico, los errores del registro y el último despliegue
  en una sola respuesta, con la orden que toca después.
- **`--fields` deja en el JSON solo lo que pides**, y `schema --brief` enseña todos los comandos en pocas líneas.
- **`logs --json` trae 100 líneas e `incidents` 25 si no pides más.** Con `--tail` y `--limit` eliges otra cantidad.

## v0.105.0 2026-12-25

- **`fundaia data` dice cuándo no cabe todo.** Una base con muchísimas tablas o un resultado con muchísimas columnas llega
  resumido, y la respuesta avisa de que hay más en vez de callárselo.

## v0.104.0 2026-12-18

- **La conexión con Fundaia aguanta a un ordenador cuántico.** `fundaia` acuerda la clave con X25519 y ML-KEM-768 a la
  vez, el estándar del NIST, así que lo que alguien grabe hoy no se podrá descifrar mañana. Con un servidor que no lo
  conozca sigue usando X25519.
- El binario de Linux x86_64 pesa unos 800 KB menos.

## v0.103.3 2026-12-20

- **Vuelven a publicarse las versiones.** Desde el 14 de diciembre el binario de Linux pesaba unos 8300 KiB,
  por encima de su presupuesto de 8 MiB, y ninguna versión salía aunque todas las pruebas pasaban. El
  presupuesto pasa a 10 MiB, que se sigue descargando en segundos. Esta versión trae lo de la 0.101, la 0.102
  y la 0.103.

## v0.103.0 2026-12-18

- **`fundaia legal-notices schedule` programa un aviso para que salga a una hora**, en hora de Madrid y como mucho a
  30 días, confirmado con el número de espacios como `send`. `reschedule` cambia la hora, `unschedule` lo cancela y
  `scheduled` enseña los programados con su hora, a cuántos van, quién los programó y, si se retuvieron, por qué.

## v0.102.0 2026-12-18

- **`fundaia project deletion <proyecto>` enseña qué se borraría al eliminar un proyecto, sin borrar nada.** Por cada
  entorno, sus servicios con sus volúmenes y lo que ocupan, sus dominios y sus copias de seguridad con lo que suman, los
  volúmenes sin servicio y si hay variables de otros proyectos que apuntan dentro, que impiden borrarlo. Con `--json`, lo
  que contesta el servidor. `fundaia project delete` sin `--confirm` enseña la misma lista antes de pedir el nombre.

## v0.101.1 2026-12-17

- **`fundaia legal-notices` prepara y manda los avisos de cambios en las condiciones, la privacidad o un precio** a quien
  administra la instancia. Con `list`, `show`, `create`, `update` y `rm` lleva los borradores; con `recipients`
  enseña a qué espacios les llega y `preview` y `test` enseñan el correo sin mandarlo; `send` lo manda de verdad,
  confirmado con el número de espacios, y nunca dos veces al mismo; `record` apunta uno que salió fuera de Fundaia y
  `retry` vuelve a poner en cola uno que falló. Con `--json`, lo que contesta el servidor.
- **`fundaia site exclude <cuenta> --confirm <cuenta>` saca una cuenta de la medición** de la web, para quien se opone.
  Olvida cómo llegó, borra los pasos del alta de los espacios que creó y no los vuelve a apuntar.

## v0.100.3 2026-12-17

- **`fundaia site analytics` enseña la medición de la web pública** a quien administra la instancia, con los visitantes,
  las páginas, los sitios de origen, las campañas, los dispositivos, los países (con la atribución de DB-IP) y el embudo
  de alta, en `--range` 24h, 7d, 30d, 90d o 12m. Con `--json`, el informe tal como lo da el servidor.

## v0.100.0 2026-12-13

- **`fundaia email plan` dice qué trae Correo sin plan**: escribir desde un dominio verificado a las personas del
  espacio y a las direcciones de prueba, hasta 100 correos al mes y 20 al día. Un envío a otra dirección lo rechaza el
  servidor con la frase que dice cuál y que hace falta un plan.

## v0.99.0 2026-12-13

- **`fundaia email broadcasts show` dice a qué hora sigue una difusión que espera al día siguiente**: "Enviando: 800 de
  6000; sigue a la 01:00 (hora de Madrid).", con la hora que da el servidor, en lugar de "sigue mañana".

## v0.87.0 2026-12-08

- **`fundaia settings --repo` también conecta a GitHub un servicio de código subido**: con `--branch`, o `main` si no
  se dice, el siguiente despliegue clona el repositorio. La ayuda de las dos opciones lo explica.

## v0.86.0 2026-12-08

- **`fundaia email withdraw` (o `desistir`) desiste del contrato de Correo** en los 14 días siguientes a
  contratarlo, como `fundaia workspace withdraw` lo hace con el plan de la plataforma: sin `--confirm` con el
  slug o el nombre del espacio, solo dice qué pasaría y hasta cuándo; con él, la suscripción de Correo se
  cancela en el momento, el espacio vuelve al plan Gratis de Correo y se devuelve lo pagado o, si se pidió
  empezar ya, la cuota de los días sin usar. El espacio sale del proyecto o de `--workspace`. Solo para quien
  contrató como particular y solo un administrador del espacio.

## v0.85.0 2026-12-08

- **`fundaia email plan --checkout` da la página de Correo en la web**, sin nombre de plan: un plan de Correo
  se contrata como el de la plataforma, marcando en la web las casillas del contrato antes de pagar en
  Stripe, y desde el terminal no hay casillas. Antes pedía `--checkout pro|escala` y abría el pago sin
  ellas. Con suscripción, o si la instancia aún no vende Correo, lo dice y no imprime nada. `--portal`
  vuelve a la página de Correo del proyecto al salir de Stripe.

## v0.84.0 2026-12-08

- **Binarios para Mac.** Cada versión trae ya compilado `fundaia` para Mac con Apple Silicon y con
  Intel, con su `sha256`, compilado y probado en un Mac de cada tipo. Un Mac se actualiza solo, como
  Linux, sin Rust ni `cargo`; `install.sh` también instala en un Mac:
  `curl -fsSL https://raw.githubusercontent.com/alhertech/fundaia-cli/main/install.sh | sh`.

## v0.83.1 2026-12-07

- **`pin-project-lite` pasa a la 0.2.19.** La 0.2.17 que llevaba `Cargo.lock` está retirada de
  crates.io por un fallo de comprobación en la macro; `cargo install --locked` avisaba de ello. No cambia
  nada de lo que hace `fundaia`.

## v0.83.0 2026-12-07

- **`workspace members` reconoce una cuenta eliminada**: la fila se queda, con el nombre "Cuenta
  eliminada", y sin GitHub, correo, papel ni última visita, como en la web. Con `--json`, cada
  miembro dice `accountDeleted`.

## v0.82.0 2026-12-07

- **`up` sube hasta 500 MB de código**, antes 100 MB. Con una plataforma anterior, el límite sigue
  siendo el suyo y la subida se rechaza con su mensaje.

## v0.81.0 2026-12-07

- **El paquete ahora es `fundaia-cli`, de ALHER TECH, S.L.** El comando sigue siendo `fundaia`.
  Se instala con `cargo install fundaia-cli`; en Linux también con
  `curl -fsSL https://raw.githubusercontent.com/alhertech/fundaia-cli/main/install.sh | sh`. Los
  binarios están en el repositorio público `alhertech/fundaia-cli` y se descargan sin cuenta de
  GitHub. El paquete `fundaia` se queda en la 0.80.0: si lo tenías, instala `fundaia-cli` una vez y
  a partir de ahí se actualiza solo.

## v0.79.1 2026-11-17

- **`billing`: facturas, datos de facturación y registro.** `billing invoices` lista las facturas de
  un espacio (número, fecha en hora de Madrid, total, trato fiscal y si está vigente, sustituida o es
  rectificativa), con `--limit` y `--cursor`; `billing invoice email <id>` reenvía el correo.
  `billing details` muestra los datos de facturación y `billing details set` los cambia; con
  `--replace` sustituye facturas ya emitidas y pregunta antes, o pide `--yes` sin terminal.
  `billing ledger --year [--quarter]` da los totales por trato fiscal, el IVA, las comisiones de
  Stripe y la entrega pendiente, y `--publish` vuelve a publicar el registro del año (dueño).
- **`billing details link`** prepara el enlace para que un cliente rellene los datos de facturación
  de su espacio, aunque aún no haya pagado; con `--preview` enseña el correo y con `--email` lo manda
  (dueño). `billing details set` avisa cuando el NIF-IVA está pendiente de VIES y sale con 0.
- **El binario pesa menos**: cada respuesta de la plataforma se lee una sola vez, lo que deja la CLI
  dentro de su presupuesto de 8 MiB con los comandos nuevos.

## v0.79.0 2026-11-17

- **Los planes a medida caducan a los 7 días y llevan un enlace de pago.** `fundaia plans custom
  list` enseña cuándo caduca cada oferta, el estado *caducado* y, debajo de la tabla, el enlace de
  pago de cada plan ofrecido; `create` y `update` imprimen el enlace y hasta cuándo vale. El nuevo
  `fundaia plans custom renew <PLAN>` vuelve a ofrecer un plan 7 días más con el mismo enlace.

## v0.78.1 2026-11-17

- **Vuelven a publicarse las versiones.** Desde la 0.76.0 el binario de Linux pesaba 15 KiB más que
  su presupuesto de 8 MiB y ninguna versión salía. Ahora se enlaza plegando el código idéntico y
  queda en unos 8150 KiB, sin cambiar nada de lo que hace. Esta versión trae lo de la 0.76.0, la 0.77.0,
  la 0.77.1, la 0.77.2 y la 0.78.0.

## v0.78.0 2026-11-17

- **`github status` dice si la GitHub App de Fundaia está instalada en tu cuenta**, y si no, el
  enlace para instalarla. `new --repo` avisa con el mismo enlace cuando el repositorio es de una cuenta
  sin la App.
- **`new --json` devuelve la respuesta de la plataforma**, `githubApp` incluido, en vez del texto para
  personas.

## v0.77.2 2026-11-17

- **`workspace invite`, `revoke` y `remove` respetan `--json`.** `invite` devuelve la respuesta de la
  plataforma (la invitación y su enlace) en una línea; `revoke` y `remove` confirman con el código de
  salida y no imprimen nada, como el resto de escrituras. Antes los tres sacaban el texto para personas.

## v0.77.1 2026-11-17

- **`workspace invite` reenvía una invitación pendiente.** Invitar otra vez a la misma dirección
  manda un correo nuevo con otros 7 días en vez de fallar con un 500; el enlace anterior deja de
  servir.

## v0.77.0 2026-11-16

- **Copias al estilo Railway.** `backups list` añade MÉTODO, DURACIÓN, FASE y DRIVE. Nuevo
  `backups show <id>` con la ruta de cada réplica. `backups restore` espera mostrando fases, avisa de los
  segundos de parada de una copia del volumen, acepta `--new-environment <nombre>` y sale con 11 si
  falla. Nuevos `backups restores`, `backups rollback` (24 h) y `backups platform` (dueño). `backups
  schedule` responde que las copias las programa el servidor.

## v0.75.2 2026-11-16

- **`fundaia dns` y `fundaia domains add --auto`**: conecta tu cuenta de Cloudflare (`dns connect cloudflare`,
  en el navegador o con `--token-stdin`) y Fundaia crea el TXT y el CNAME de tus dominios propios.
  `domains automate <id> [--replace]` los crea en un dominio ya añadido; si el nombre ya apunta a otro
  sitio, no se toca sin `--replace`. `dns providers`, `dns detect`, `dns connections` y `dns disconnect`
  completan el grupo. `domains add --json` ahora imprime la respuesta del servidor.

## v0.75.1 2026-11-16

- **La 0.75.0 no llegó a publicarse**: sus novedades (los planes, la facturación del espacio y los
  planes a medida) salen con esta versión.

## v0.75.0 2026-11-16

- **`fundaia plans`, `fundaia workspace billing` y `fundaia plans custom`**: los planes con su uso
  incluido y sus precios por unidad, la facturación del espacio con el exceso y la salida de cada
  servicio, y los planes a medida para quien administra la instancia.
- **`fundaia costs` habla de exceso sobre lo incluido**, y `fundaia volumes resize` dice que el tamaño
  es un tope: se cobra lo que ocupan los archivos.

## v0.74.0 2026-11-16

- **`fundaia account notices`** dice a qué correo llegan los avisos de la plataforma; `set <correo>`
  los manda a otra dirección sin cambiar la cuenta y `clear` los devuelve al correo de la cuenta.

## v0.73.1 2026-11-16

- **`fundaia database updates` ya no falla cuando el servidor no puede medir el disco libre**: lo
  toma como desconocido y no avisa de falta de sitio.

## v0.73.0 2026-11-16

- **`fundaia profiles` y `fundaia use <perfil>`**: listan los perfiles guardados y cambian el que se
  usa por defecto. Sirven para tener dos cuentas de la misma instancia a mano.
- **`fundaia login --as-profile` ya no cambia el perfil por defecto** cuando hay otro: guarda el
  nuevo y dice cómo usarlo (`--profile` o `fundaia use`), para no desplegar con la cuenta equivocada.

## v0.72.0 2026-11-16

- **`fundaia database`**: `updates` dice qué versión de PostgreSQL corre una base y cuál hay, con el
  tiempo estimado y la pausa de las consultas; `upgrade` la actualiza (`--minor`, `--major`)
  enseñando cada fase; `show` y `rollback` siguen o deshacen una actualización; `pooler` activa las
  conexiones sin cortes en una base creada antes de que existieran.

## v0.70.0 2026-11-02

- **Un token de una cuenta sin segundo factor dice qué hacer**: la plataforma lo rechaza con un 403
  (`second_factor_required`), `fundaia` imprime su mensaje, que dice que añadas una passkey o una app
  de autenticación en Cuenta > Seguridad, y avisa de que este mismo token vuelve a servir en cuanto
  la cuenta lo tenga. Sale con el código 6, como cualquier `forbidden`.
- **`fundaia chat delete` ya no dice que quien administra la instancia puede borrar mensajes de
  otros**: solo los borra quien los escribió, y la ayuda cuenta que a los 30 días su texto se borra
  del todo.
- **`fundaia workspace closure`, `close` y `reopen`**: dicen si un espacio se está cerrando, hasta
  cuándo se pueden descargar sus datos y cuánto se guarda su facturación; lo cierran (con
  `--confirm` y su nombre) y lo reabren mientras corren sus 30 días. `workspace list` lo enseña en la
  columna *cierre*.
- **`fundaia backups download <copia>`** baja el archivo de una copia a disco por trozos, sin
  cargarlo entero en memoria, con el nombre que propone el servidor o el de `-o`; no pisa un archivo
  sin `--force`. **`backups export <proyecto>`** lista la última copia de cada volumen y
  **`backups prepare`** hace las que falten.
- **`fundaia account delete`** dice qué pasaría al borrar tu cuenta y dónde se hace: en el
  navegador, nunca con un token.
- **`fundaia workspace withdraw`** (alias `desistir`): desiste del plan de la plataforma en los 14
  días siguientes a contratarlo. Sin `--confirm <espacio>` dice hasta cuándo puedes y qué pasa;
  con él cancela la suscripción y dice cuánto se te reembolsa.
- **`fundaia email plan` dice que los precios llevan el IVA incluido**.

- `fundaia domains list` muestra, junto al CNAME, el registro TXT que demuestra que un dominio propio
  es tuyo mientras falte.

## v0.69.0 2026-10-30

- **`fundaia settings --analytics` dice que la analítica viene apagada**: la plataforma ya no cuenta
  visitas hasta que la enciendes con `--analytics on`.

## v0.68.0 2026-10-24

- **El correo se llama fundaia-send en la terminal**: `fundaia email connect` escribe en el servicio
  `FUNDAIA_SEND_API_KEY` y `FUNDAIA_SEND_API_URL`, las variables que lee el SDK fundaia-send, y la
  ayuda de `email`, `keys`, `webhooks` y `broadcasts` habla de la API fundaia-send, de la cabecera
  `webhook-signature` y del marcador `{{{UNSUBSCRIBE_URL}}}`.

## v0.67.2 2026-10-24

- **`fundaia email attachment <correo> <adjunto>`** descarga un adjunto de un correo enviado, por su
  nombre o su posición, en la salida estándar o con `--output`; `fundaia email received attachment`
  hace lo mismo con uno recibido.
- **`fundaia email plan`** ya no sugiere `--checkout` a un espacio con suscripción, que el servidor
  rechazaba: el cambio de plan va por `--portal`.
- **`fundaia email connect`** dice qué clave queda revocada cuando el servicio ya estaba conectado.

## v0.67.1 2026-10-23

- **El binario vuelve a pesar menos de 8 MiB**: la 0.67.0 con `fundaia email` se pasaba y no llegó a
  publicarse. El TLS va ahora con `ring` y la configuración se lee con un parser de TOML más ligero;
  los archivos que ya tienes (`config.toml`, `versions.toml`) se leen igual.

## v0.67.0 2026-10-23

- **`fundaia email`**: el Correo de cada proyecto desde la terminal. Sin subcomando, el resumen:
  cómo sale el correo (en el modo de pruebas lo dice, porque nada sale de la plataforma), lo que
  falta para empezar, los últimos 30 días, la dirección de la API, el SMTP y,
  en un espacio con plan, lo gastado frente a su tope. `email send` (`--to`/`--cc`/`--bcc`
  repetibles, `--html`/`--html-file`, `--text`/`--text-file`, `--attach`, `--tag nombre=valor`,
  `--header`, `--schedule "in 10 minutes"`, `--template` con `--var`, `--idempotency-key`),
  `list` (`--status`, `--search`, `--before`), `show` (destinatarios, eventos y texto; `--html`),
  `cancel` y `reschedule --at`. `email domains` añade, enseña cada registro DNS con su estado y su
  valor entero para copiarlo, verifica, publica en el DNS de la instancia (`dns`) y cambia
  seguimiento, TLS y recepción (`set`); `keys` crea claves `fdm_…` que se imprimen una sola vez
  (`--sending`, `--domain`) y `connect <servicio>` deja la clave y la dirección de la API en un
  servicio (con `--env`, en ese entorno). Además `audiences`, `contacts <audiencia>`
  (`list --search --offset`, `import archivo.csv`), `broadcasts` (`send --at`, `test --to`,
  recuentos en `show`), `templates` (`publish`, `duplicate`, `preview --var`, `--fallback`),
  `webhooks` (secreto una sola vez, `deliveries` y `retry`), `received` (`raw` escribe el `.eml`),
  `suppressions`, `requests` y `plan` (`--checkout pro|escala` y `--portal` imprimen la dirección
  de Stripe). Los nombres valen donde valen ids, y lo que borra pide `--confirm` con el nombre.
  Enviar es `starts` en `fundaia schema`.

## v0.66.1 2026-10-22

- **Los borrados dicen qué pasa con las DNS**: `fundaia project delete`, `fundaia delete`,
  `fundaia env rm` y `fundaia domains remove` enseñan los registros DNS de dominios propios que la
  plataforma ha borrado y, en amarillo, los que siguen apuntando a Fundaia y tienes que borrar tú.
  Con `--json`, `{ "deleted" | "removed", "dns": { "removed": […], "left": […] } }`. Con un
  servidor anterior, que contestaba sin cuerpo, siguen funcionando igual.

## v0.66.0 2026-10-21

- **`fundaia chat`**: el chat de cada proyecto desde la terminal. Sin subcomando (o `chat inbox`),
  lo que no has leído en cada proyecto y dónde te mencionaron; `chat channels`, `chat read [canal]`
  (`--before`, `--limit`, `--thread msg_…` para un hilo, `--mark-read`), `chat send` (`--channel`,
  `--thread`, `-` lee la entrada estándar; `@login` se convierte en mención), `edit`, `delete`
  (con `--confirm <msg_…>`), `react`, `pin` (`--unpin`), `search`, `channel-add` y `channel-edit`
  (`--topic`, `--announces all|failures|none`, `--archive`, `--restore`). Los avisos de la
  plataforma salen firmados por Fundaia.
- **`fundaia board`**: el tablero kanban del proyecto por columnas con su resumen
  (`--assignee me|nadie|…`, `--label`, `--service`, `--search`); `board show T-12` con su
  descripción y su historia, `add` (`--column`, `--priority`, `--assignee`, `--service`, `--label`,
  `--due`, `--body`, `--from-message msg_…`), `move T-12 hecho`, `edit` (`''` vacía responsable,
  servicio o fecha), `archive`, `restore`, `comment` y `archived`. Las columnas también en
  castellano: por-hacer, en-curso, revision, hecho. Todo con `--json` y `--project`.

## v0.65.0 2026-10-20

- **`fundaia run` y `fundaia shell`**: ejecuta un comando o abre tu shell con las variables resueltas
  del servicio (`--env` para otro entorno), sin escribirlas en disco ni imprimirlas salvo con
  `--print`; las selladas no salen, Ctrl-C llega al comando y su código de salida es el tuyo.
- **`fundaia monitors add --heartbeat --every 5m|--cron "0 3 * * *" --zone … --grace … --task …`**
  crea monitores de cron e imprime su URL con ejemplos; `fundaia monitors rotate` le da una nueva.
- **`fundaia settings --autoscale 1-5 --target-cpu 70 --target-rpm 600 --cooldown 5m`** (o `off`)
  ajusta las réplicas solas, y `fundaia replicas` enseña la política y sus últimas decisiones.
- **`fundaia webhook add`** reconoce Telegram, Teams y Google Chat.

## v0.64.0 2026-10-20

- **Incidentes y mantenimientos**: `fundaia status-page incident list|open|update|resolve|edit|
  edit-update|delete-update|rm` y `fundaia status-page maintenance list|schedule|cancel` publican lo
  que pasa en la página de estado de un proyecto; `status-page --timezone` elige la zona horaria.
- **`fundaia platform-status`**: el estado de Fundaia; sus subcomandos `incident …` y
  `maintenance …` dejan a quien administra publicar los de la plataforma. Todo con `--json`.

## v0.63.0 2026-10-20

- **`fundaia costs`**: previsión de fin de mes del espacio o de un proyecto (`--project`), con el
  desglose por servicio y `--json`.
- **`fundaia budget`**: consulta, pone (`--euros`, `--sleep`) o quita el presupuesto de un proyecto.
- **`fundaia savings`**: lista las recomendaciones de ahorro, las aplica (`apply`, con `--confirm`
  para las que borran), las descarta o las recupera.
- **`fundaia digest`**: previsualiza el resumen semanal, te lo envía ahora o lo activa y desactiva
  para ti.

## v0.62.0 2026-10-20

- **`fundaia analytics <proyecto> [servicio]`**: visitantes, páginas vistas, fuentes, países y
  dispositivos de un servicio o de todo el proyecto, con `--range 24h|7d|30d|90d|12m`, una línea de
  chispas y `--json`.
- **`fundaia drains`**: lista, añade (`--kind betterstack|axiom|datadog|loki|otlp|http --secret …
  --endpoint …`), cambia, prueba y quita los envíos de logs de un proyecto.
- **`fundaia settings --analytics on|off`**: enciende o apaga la analítica web de un servicio.

## v0.61.0 2026-10-20

- **`fundaia templates show <clave>`**: una plantilla con detalle: servicios, imágenes y versiones,
  volúmenes, variables sin valores, memoria, coste y su página pública.
- **`fundaia deploy-link`** (`--stack <clave>` o `--repo propietario/nombre [--branch] [--root]`,
  `--name`, `--theme oscuro|claro|auto`, `--html`): imprime el botón *Desplegar en Fundaia* listo
  para pegar en un README; con `--json`, el enlace, la imagen y los dos fragmentos.

## v0.60.0 2026-10-20

- **`fundaia changelog --platform`**: lo que trae cada versión de la plataforma, leído de la
  instancia (la última; o una versión, `--since`, `--all` o `-n`, y `--json`), sin token. En
  `fundaia schema`, `changelog` pasa de `local` a `reads`.

## v0.59.0 2026-10-20

- **`fundaia ask`**: pregunta al asistente de la instancia (`--project`, `--service`,
  `--conversation`, `--list`); la respuesta llega en directo y los cambios que propone se confirman
  con s/N, nunca solos. Con `--json`, la conversación y el último mensaje.
- **`fundaia search`**: busca en todos los proyectos que ves (`--kind`, `--limit`, `--json`).

## v0.58.0 2026-10-20

- **`fundaia forum`**: el foro de la instancia desde la terminal: `forum` con `--category`,
  `--sort` y `--search`; `forum show`, `post` (con `--body`, `--file` o la entrada estándar),
  `reply`, `vote`, `solve` (`--clear` la desmarca) y `moderate` (`--pin`, `--lock`, `--hide` y sus
  contrarios). Todo con `--json`.

## v0.57.0 2026-10-19

- **`fundaia project notes <proyecto>`**: imprime las notas del proyecto con quién las editó por
  última vez; `--set FICHERO` las sustituye (`-` lee de la entrada estándar) y `--clear` las borra.

## v0.56.0 2026-10-19

- **`fundaia project picture <proyecto>`**: dice qué foto tiene el proyecto; con `--file` sube una
  (PNG, JPEG, WebP, GIF, SVG o ICO, hasta 512 KB), con `--find` la busca en los repositorios de
  sus servicios y con `--remove` la quita. `--json` contesta lo que contesta la API.

## v0.55.3 2026-10-17

- Un nombre de proyecto, servicio o espacio que no existe sale con 3 (`not_found`) y uno que
  coincide con dos con 4, igual que un número de despliegue que el servicio nunca tuvo y un
  `--confirm` que falta o no coincide; antes era 1 y reintentable.
- `logs -f` respeta `--tail`: enseña las últimas líneas y sigue desde ahí, en vez de las 2000
  primeras y un salto al directo. Una línea que contenga `event: end` ya no corta el stream.
- `upgrade --check` ya no instala nada y `upgrade` descarga una sola vez.
- `watch` se rinde a la primera con un token rechazado (401, 403, 404) en vez de reintentar cuatro
  minutos y medio.
- `variables import` quita las comillas de `KEY="valor" # nota`.
- Los puntos de estado de `fundaia status` vuelven a tener color.
- Un `config.toml.tmp` que dejó un cierre a medias ya no impide guardar.
- Dependencias al día; el binario baja de 8,0 a 6,8 MiB.

## v0.55.0 2026-10-16

- `fundaia freeze status|now|window|lift <proyecto>`: congela los despliegues del proyecto (o del
  entorno de `--env`, con `--env-only`) desde ahora o en una ventana semanal (`"V 18:00 - L 08:00"`),
  dice hasta cuándo y qué está retenido, y la levanta.
- `fundaia schedule list|add|rm <proyecto> <servicio>`: reiniciar, desplegar, dormir o despertar un
  servicio más tarde, con `--at "2026-10-20 22:00"` (o `--at 2h`) o `--cron "0 4 * * *"`.
- `fundaia env auto-promote list|add|rm <proyecto>`: reglas que promueven solas de un entorno a otro
  cuando la versión del origen lleva `--minutes` sana.
- `fundaia env protect|unprotect <proyecto> <entorno>`, y `--confirm <entorno>` en `deploy`,
  `redeploy`, `rollback`, `stop`, `bulk`, `up`, `env promote`, `vars set|unset|import`,
  `shared set|unset` y `volumes remove` (`--confirm-env` en `vars seal` y `backups restore`).
  `fundaia envs` marca los protegidos.
- `--force` en `deploy`, `redeploy`, `bulk`, `up` y `env promote` despliega aunque el entorno esté
  congelado, y queda en el historial. Un entorno congelado sale con el código 7 (`deploy_frozen`).

## v0.54.0 2026-10-16

- `fundaia replicas <proyecto> <servicio>`: los contenedores que sirven un servicio, el principal y
  sus réplicas, con el servidor, el puerto y si están en marcha.
- `fundaia settings … --replicas N [--spread-replicas true]`: las réplicas ya se aplican (de 1 a 10)
  y pueden repartirse entre servidores.
- `fundaia servers label <servidor> region=eu ssd [--rm clave]`: las etiquetas de un servidor; `fundaia
  servers add` acepta `--label`.
- `fundaia env require <proyecto> <entorno> region=eu ssd` (o `--clear`): las etiquetas que un entorno
  pide a su servidor; `env server` dice cuáles pide y cuáles le faltan al suyo.
- `fundaia servers rebalance [--apply] [--threshold N]`: el plan para repartir la memoria entre los
  servidores, y con `--apply` las mudanzas, de una en una.
- `fundaia servers metrics <servidor> [--range 1h|24h|7d]`: memoria, CPU de los contenedores, disco y
  contenedores en marcha de un servidor, con su historia.
- `fundaia servers bootstrap [--user deploy] [--script]`: el comando que prepara una máquina nueva y la
  clave pública de la plataforma.
- `fundaia servers test <conexión> [--identity]`: prueba una conexión sin guardar nada; sale con 9 si
  podman no contesta, y dice por qué.
- `fundaia monitors list|show|add|edit|rm|pause|resume`: monitores HTTP de una ruta de un servicio
  (`--path`, `--internal` para ir por la red interna, `--wake` para despertarlo) o de cualquier
  dirección (`--url`), con `--every 30s`, `--timeout`, `--expect 2xx`, `--keyword` y `--failures`.
  `list` enseña el estado y la disponibilidad de 24 horas y 30 días; `show`, la línea del tiempo de
  respuesta del último día. `rm` pide el nombre con `--confirm`.
- `fundaia alerts list|add|edit|rm|pause|resume`: alertas de un servicio por sus logs
  (`--logs ERROR --count 5 --minutes 5`, `--regex`), por su porcentaje de respuestas 5xx
  (`--error-rate 5`) o por su p95 (`--latency 800`), con `--min-requests` y `--cooldown`.
- `fundaia watch` dice cuándo un monitor cae o vuelve y cuándo una alerta se dispara o se resuelve.
- `fundaia rules <proyecto> <servicio>` enseña las reglas de la pasarela de un servicio público:
  redirecciones, cabeceras de respuesta, CORS, rutas a otros servicios y páginas de error.
  `--try <url> [--method] [--origin]` dice qué haría la pasarela con esa dirección, sin mandar nada.
- `fundaia redirects list|add|rm`: de un host del servicio a otro (conservando ruta y consulta) o de
  una ruta (`/viejo`, `/blog/*` con `:splat` en el destino), con `--status 301|302|307|308`.
- `fundaia headers list|set|rm|security`: cabeceras en cada respuesta; `--override` sustituye la del
  servicio y `security` añade HSTS, `X-Content-Type-Options`, `Referrer-Policy`, `X-Frame-Options` y
  `frame-ancestors` donde falten.
- `fundaia cors <proyecto> <servicio> --origin … [--method] [--header] [--expose] [--credentials]
  [--max-age]`, o `--off`: la pasarela contesta el preflight sin despertar el servicio.
- `fundaia routes list|add|rm`: un prefijo (`/api`) de los hosts del servicio lo atiende otro servicio
  público del mismo entorno; `--strip` le quita el prefijo. `list` dice si una ruta está rota.
- `fundaia error-page <proyecto> <servicio> 502|503|504|waiting [fichero|-] [--default] [--off]`: el
  HTML de las páginas de error de la pasarela y la página de espera mientras despierta.
- `fundaia requests` nombra también lo que la pasarela contesta sola: `redirección`, `preflight cors` y
  `ruta rota`.

## v0.53.0 2026-10-16

- `fundaia servers list|show|add|cordon|uncordon|failover|drain|rm`: las máquinas en las que despliega la
  instancia, con su memoria libre, sus CPUs, sus entornos y sus contenedores. `add` prueba la conexión
  por SSH antes de guardar; `drain --dry-run` enseña a dónde iría cada entorno.
- `fundaia env server <proyecto> <entorno>` dice en qué servidor corre un entorno y cómo fue su última
  mudanza; `fundaia env move <proyecto> <entorno> --to <servidor> [--wait]` lo muda con sus datos.
- `fundaia env promote <proyecto> <origen> <destino> [servicios…] [--dry-run]`: despliega en el
  destino las imágenes que corren en el origen, sin construir; `--dry-run` enseña qué cambiaría.
- `fundaia env copy-data <proyecto> <origen> <destino> [servicios…] --confirm <destino> [--dry-run]`:
  sustituye los datos de los volúmenes del destino, con copia de seguridad antes.
- `fundaia env diff <proyecto> <a> <b>`: las variables que cambian entre dos entornos, en colores; los
  secretos solo dicen si son iguales.
- `fundaia env new … --ttl 7d` y `fundaia env expire <proyecto> <entorno> <3d|never>`: entornos que se
  borran solos. `fundaia envs` enseña cuándo caduca cada uno.
- `fundaia watch` dice *promovido desde otro entorno* cuando un despliegue viene de una promoción.
- `fundaia requests <proyecto> <servicio> [--status 5xx] [--method] [--path] [-n N] [-f]`: las
  últimas peticiones que contestó la pasarela, con el resumen (p50, p95, % de `5xx`); `-f` las sigue
  en vivo y, con `--json`, escribe un objeto por línea.
- `fundaia allow <proyecto> <servicio> <ip|red>… [--add] | --clear | --list`: solo esas direcciones
  o redes (IPv4 o IPv6, CIDR) llegan al servicio; las demás reciben un `403`.
- `fundaia ratelimit <proyecto> <servicio> <n>/min | off`: como mucho N peticiones por minuto de
  cada dirección; el resto recibe un `429`.
- `fundaia service` dice si un servicio tiene lista de direcciones o límite de peticiones.
- `fundaia deployments [--active] [--failed] [--limit]`: los despliegues en curso y los de las últimas
  24 horas de todos tus proyectos, con las seis etapas en una columna, el motivo, quién, el commit y
  cuánto tardó.
- `fundaia status-page <proyecto> [on|off] [--title] [--services web,api] [--rotate]`: la página de
  estado pública del proyecto; sin `on`/`off` dice si está publicada, su enlace y qué ve quien entra.
- `fundaia settings … --awake "L-V 08:00-20:00" [--awake-tz Europe/Madrid] [--awake-prewarm false]`:
  las horas en que un servicio tiene que estar encendido; `--awake off` las quita. `fundaia service`
  las enseña en palabras.
- `fundaia bulk deploy|restart|sleep|wake <proyecto> [servicios…]`: varios servicios de un entorno a
  la vez, o todos (con `--env` para otro entorno). Despliega primero lo que otros usan y enseña, de
  cada servicio, si arrancó y con qué despliegue o por qué no. Sale con error solo si no arrancó
  ninguno.
- `fundaia hooks list|add|rm <proyecto> <servicio>`: deploy hooks, URLs secretas que despliegan el
  servicio con un `POST`. `add` imprime la URL una sola vez, con el `curl` para probarla.
- `fundaia deploy --no-cache` construye cada paso de nuevo, sin la caché de capas; `history` lo marca
  *sin caché*.
- `fundaia settings … --auto-rollback true`: vuelve sola a la versión anterior si una nueva se cae en
  sus primeros diez minutos. `fundaia watch` cuenta cuándo lo hace y por qué, y los despliegues que
  pide un deploy hook.
- `fundaia import docker-compose.yml [--repo owner/name] [--branch] [--project] [--deploy]`: un
  `.yml` o `.yaml` se lee como un docker-compose y se convierte en servicios, en un proyecto nuevo o,
  con `--project`, en uno que existe (en `--env`). Lista lo que se omitió y las variables pendientes.
- `fundaia stack list`, `fundaia stack new <clave> [--name] [--workspace] [--no-deploy]` y
  `fundaia stack add <proyecto> <clave> [--env] [--no-deploy]`: plantillas de varios servicios
  (WordPress, Ghost, Metabase, Umami, n8n, Directus, Plausible, Gitea, Uptime Kuma, Listmonk).
- `fundaia duplicate <proyecto> <servicio> <nombre-nuevo> [--no-deploy]`: otro servicio igual en el
  mismo entorno.

## v0.52.3 2026-10-16

- Ya no hay binarios de macOS en las releases: en un Mac, `cargo install fundaia`. `install.sh` lo
  dice en vez de intentar una descarga que no existe, y `fundaia upgrade` ya iba por ahí.

## v0.52.1 2026-10-16

- El binario pesa un 16 % menos (`panic = "abort"`): la 0.52.0 pasaba de los 8 MiB que se permiten y
  se quedó sin publicar, así que esta es la primera que trae todo lo de la 0.40.0 en adelante.

## v0.52.0 2026-10-15

- `fundaia workspace 2fa on|off [--workspace]`: exigir doble factor a los miembros de un espacio.
  `workspace members` muestra quién lo tiene en la columna `2fa`.

## v0.51.0 2026-10-15

- `fundaia import <archivo> [--name] [--workspace] [--deploy]`: crea un proyecto desde el manifiesto
  que escribe `fundaia export`, y lista los secretos que faltan con la orden que rellena cada uno.

## v0.50.0 2026-10-15

- `fundaia previews <proyecto> [on|off]`: entornos de preview por pull request; sin argumento dice si
  están activados y cuáles hay abiertos.

## v0.49.0 2026-10-15

- `fundaia pull <proyecto> <servicio>`: mira si hay una imagen nueva detrás de la etiqueta de un
  servicio de imagen y, si la hay, la despliega.
- `fundaia settings … --auto-update true|false`: que lo haga solo cada seis horas.
- `fundaia watch` nombra los despliegues por una imagen nueva.

## v0.48.0 2026-10-15

- `fundaia tasks add <proyecto> <servicio> <nombre> "0 3 * * *" -- <comando>`, `tasks list`,
  `tasks edit [--schedule] [--name] [--pause|--resume] [-- comando]`, `tasks rm`, `tasks run` (espera
  a que acabe e imprime la salida; `--no-wait` no) y `tasks runs`: comandos que un servicio ejecuta
  solo, con horario cron en UTC.
- `webhook add --events` acepta `task-failed`.

## v0.47.0 2026-10-15

- `fundaia files ls <proyecto> <servicio> [ruta]`, `files cat` y `files get [-o destino]`: recorre,
  lee (primeros 256 KB, secretos tapados) y descarga (hasta 20 MB) los archivos de los volúmenes de
  un servicio en marcha.

## v0.46.0 2026-10-15

- `fundaia exec <proyecto> <servicio> -- <comando>`: ejecuta un comando en el contenedor que está
  sirviendo; la salida va a stdout y stderr tal cual (secretos tapados) y el código de salida, en
  `--json` como `exitCode`.

## v0.45.0 2026-10-15

- `fundaia settings <proyecto> <servicio> --deploy-tags "v*"`: el servicio despliega el tag más alto
  que encaje en vez de cada push a la rama; vacío vuelve a seguir la rama.

## v0.44.0 2026-10-15

- `fundaia shared list <proyecto>`, `shared set <proyecto> CLAVE valor [--secret] [--env-only]` y
  `shared unset`: variables que reciben todos los servicios del proyecto (o solo los de `--env`).

## v0.43.0 2026-10-15

- `fundaia settings <proyecto> <servicio> --pre-deploy "npx prisma migrate deploy"`: un comando que
  corre con la imagen nueva antes de cambiar de contenedor; si falla, sigue la versión anterior.

## v0.42.0 2026-10-15

- `fundaia maintenance <proyecto> <servicio> [--message …] [--off]` pone o quita el modo
  mantenimiento; `fundaia protect <proyecto> <servicio> --user <usuario>` pide la contraseña sin
  mostrarla (o la lee de `--password`, `FUNDAIA_SERVICE_PASSWORD` o una tubería) y `unprotect` la
  quita. `fundaia service` dice si está en mantenimiento o protegido.

## v0.41.0 2026-10-15

- `fundaia project star <proyecto>` y `project unstar`: los favoritos salen los primeros en tus
  listas y `fundaia projects` los marca con ★.

## v0.40.0 2026-10-15

- Avisos por webhook: `fundaia webhooks <proyecto>` los lista con su último envío; `webhook add
  <proyecto> <url> [--name] [--format slack|discord|json] [--events …]` añade uno (y enseña una
  vez el secreto de la firma si es JSON); `webhook set --events/--pause/--resume/--name`, `webhook
  rm` y `webhook test`, que sale con 9 si el destino no lo aceptó.

## v0.39.0 2026-10-15

- Entornos: `fundaia envs <proyecto>` los lista; `env new <proyecto> <nombre> [--from <entorno>]
  [--empty] [--no-deploy]` crea uno como copia de otro (o vacío) y dice qué pasó con cada servicio;
  `env rename`, `env rm --confirm <entorno>` y `env copy <proyecto> <servicio> --to <entorno>`
  copia un servicio a otro entorno.
- `--env <entorno>` (o `FUNDAIA_ENV`) en cualquier comando: `fundaia --env staging deploy tienda
  api` despliega el de staging. Sin él, todo sigue yendo a producción, también contra una instancia
  anterior a los entornos. `fundaia service` dice en qué entorno está cuando no es el de por defecto.

## v0.38.0 2026-10-15

- **`fundaia data` con ClickHouse.** `tables`, `query` y `run` leen y cambian también un
  ClickHouse del catálogo; `run --preview` avisa de que no se puede ensayar, porque ClickHouse no
  tiene transacciones.

## v0.37.0 2026-10-15

- **`fundaia data` con MySQL, SQLite y MongoDB.** `tables`, `query` y `run` funcionan con las cuatro
  bases de datos del catálogo; con MongoDB la sentencia es un comando JSON
  (`fundaia data query tienda Mongo '{"find": "users"}'`) y la tabla habla de colecciones y
  documentos.
- **`--preview` cuando no se puede ensayar.** Si la base de datos no puede deshacer la sentencia
  (MongoDB, o un cambio de esquema en MySQL), `run --preview` lo dice y no ejecuta nada, en lugar de
  imprimir un ensayo que no ocurrió.
- **Qué variable falta.** Una base de datos sin credenciales nombra las variables que le faltan.

## v0.36.2 2026-09-24

- `workflows runs` vuelve a leer la lista: el servidor manda cada job resumido (sin `id`) y el CLI
  lo exigía entero, así que cualquier proyecto con una ejecución contestaba `missing field id`.
- La columna `rama` de `workflows runs` dice el repositorio (`dueño/repo@main`), como `workflows
  list` y la web: un proyecto que sigue dos repositorios tiene dos `main`.

## v0.36.0 2026-09-24

- `fundaia skill` genera una skill de Claude Code a partir de los comandos de esta versión y
  `fundaia skill install [--project]` la deja en `.claude/skills/fundaia/SKILL.md`, para que los
  modelos conozcan los comandos nuevos. Se regenera volviendo a ejecutar `install` tras actualizar.

## v0.33.0 2026-09-24

- Diagnóstico desde la terminal, con el mismo JSON que las herramientas MCP: `attention` (alias
  `inbox`) reúne lo que está mal en todos tus proyectos, lo peor primero y con la siguiente llamada
  ya escrita; `health <proyecto>` da un veredicto por proyecto y por servicio; `diagnose <proyecto>
  <servicio>` lista los hallazgos con su siguiente paso; `variables audit <proyecto>` encuentra las
  referencias `${{ … }}` que no se resuelven y sugiere el nombre más parecido.
- `grep <proyecto> <texto>` busca en los logs de todos los servicios a la vez (`--service`,
  `--level`, `--stream`, `--hours`, `--limit`). Es un comando hermano de `logs` porque `logs
  <proyecto> <servicio>` es posicional y un subcomando `search` chocaría con un proyecto llamado así.
- `deps`, `export [-o fichero]`, `compare [desde] [hasta]`, `probe [ruta]` y `wake`: de quién
  depende un servicio y en qué orden redesplegar, el proyecto como manifiesto JSON, dos despliegues
  comparados, una petición al contenedor sin salir de la máquina y despertar un servicio dormido.
- `workflows stats <proyecto>` (tasa de éxito, duraciones, racha en rojo, inestables) y `workflows
  wait <id> [--timeout]`, que sale con 11 si la ejecución no termina bien.
- Arreglos con Claude Code: `fix deployment <proyecto> <servicio> [N]` (`fix <id>` sigue siendo el
  de las incidencias), `security scan|show|list` (`scan --fix --wait` espera al pull request) e
  `issue incident|deployment|security-scan <id>`.

## v0.32.1 2026-09-23

- Arranca antes y hace menos viajes: sin runtime asíncrono para `--help`, `guide`, `schema` o
  `completions`, un solo cliente HTTP, peticiones independientes a la vez (`variables list
  --reveal` con 12 secretos: 397 → 139 ms) y logs largos en bloques en vez de línea a línea.
- El texto que llega del servidor (asuntos de commit, logs de workflows, nombres, dominios,
  capacidades, mensajes de fallo) se limpia de secuencias de escape antes de pintarse.
- `--no-color` apaga también el azul del stream `deploy` y el cian de los servicios dormidos.
- `approvals`, `incidents` y `autofix` dicen "hace 2 días" en vez de `29831640m 0s`.
- Un carácter no ASCII partido entre dos trozos de red ya no sale como `��`.

## v0.31.0 2026-09-16

- `fundaia settings --repo owner/nombre` y `--branch rama` cambian de dónde sale un servicio
  creado desde GitHub. Es la forma de seguir desde el terminal un repositorio que se renombró
  en GitHub antes de que la plataforma aprendiera a hacerlo sola (y de mover un servicio a otra
  rama sin borrarlo). Solo para servicios que vienen de un repositorio; lo lee el siguiente
  despliegue.

## v0.30.0 2026-09-15

- `fundaia data` (alias `sql`): `tables` lista las tablas de un componente PostgreSQL, `query`
  ejecuta una lectura y `run` es la primera forma de **escribir** en una base de datos desde fuera
  del servidor: una sentencia, transacción READ WRITE, apuntada en la actividad del proyecto con el
  texto ejecutado. `run --preview` la ejecuta y deshace, y el recuento que imprime es exactamente
  el que tocaría de verdad: la forma de pillar un `WHERE` olvidado antes de que cueste. Sin
  `--preview` exige `--confirm <servicio>`. Antes la única vía era SSH y `podman exec … psql`.

## v0.29.0 2026-09-14

- `fundaia history <proyecto> <servicio> --commit <hash>` lista solo los despliegues de ese
  commit: el que lo construyó, el reintento, la vuelta atrás. Con `--json` es la misma forma que
  sin el flag. Sirven los siete primeros caracteres.

## v0.28.0 2026-09-13

### `fundaia workflows`

Los pipelines de un proyecto desde la terminal: `workflows list` enseña los ficheros de
`.fundaia/workflows` por rama (`--refresh` vuelve a mirar), `workflows runs` las ejecuciones,
`workflows run <proyecto> <fichero> --input clave=valor` arranca uno a mano y contesta al instante,
`workflows show` lista los jobs con el paso que falló, `workflows logs` imprime lo que dijo un job,
`workflows cancel` y `workflows rerun` hacen lo que dicen y `workflows artifact` descarga el
`.tar.gz` que un job guardó. Todo con `--json`, con la misma forma que las herramientas MCP.

## v0.27.0 2026-09-12

### Todo orientado a agentes

La mayoría de las invocaciones de este binario ya no las escribe una persona, y lo que le faltaba
era justo lo que una persona no necesita.

- **El código de salida dice de qué clase fue el fallo.** Antes todo salía con `1`, así que
  distinguir "no hay ningún proyecto que se llame así" de "no se llega a la instancia" era leer
  una frase escrita para alguien. Ahora `3` es un nombre que no existe, `4` una negativa, `5` sin
  token, `6` sin alcance, `7` un nombre ocupado o un despliegue en curso, `8` un límite de
  peticiones, `9` algo de fuera (GitHub, la máquina), `10` la instancia inalcanzable, `11` el
  despliegue que falló, `1` un error nuestro y `2` los argumentos, que es de `clap`. Los números
  no se mueven nunca.
- **`--json` lleva `exit` y `retryable` en el error**, para que el objeto y el código de salida no
  cuenten dos historias del mismo fallo. `retryable` solo es cierto en `1`, `8`, `9` y `10`.
- **`error.code` nombra la clase cuando no contestó ningún servidor**: `unreachable`,
  `deployment_failed`, `internal_error`. Sustituye al `cli_error` que cubría los tres, y cada
  valor posible es uno de los que publica `fundaia schema`.
- **Una negativa nuestra se clasifica como la del servidor.** No tener perfil configurado era un
  fallo sin clase, y ahora es `unauthorized`: la solución es `fundaia login`, que es lo que dice
  esa clase. Un `--url` apuntando a otro host que el del perfil es `validation_failed`.
- **`fundaia schema` es la superficie entera**: cada comando, cada argumento, cada variable de
  entorno y la tabla de códigos de salida, en JSON, generado desde el propio parser como los
  scripts de completado, así que no puede discrepar de lo que el parser acepta. Cada comando lleva qué
  hace (`reads`, `writes`, `starts`, `destroys`, `local`), las mismas cuatro palabras con las que
  están anotadas las herramientas MCP.
- **`fundaia guide` es el briefing de la plataforma**: que crear un servicio lo despliega, que una
  conexión es una referencia y nunca una copia, qué significa cada salida. Viaja dentro del
  binario, así que contesta sin instancia y sin token, que es la máquina en la que alguien
  averigua si merece la pena entrar. La instancia sirve lo mismo en `/agent.md`.
- `--no-color` dejaba un escape en la cabecera de cada tabla: era la última línea del programa que
  aplicaba un `Style` directamente en vez de pasar por el tema.

## v0.26.0 2026-09-10

- `fundaia new --template claude-code` pide el setup token en la terminal cuando la cuenta tiene
  que dar el suyo (todo el mundo salvo quien administra la instancia), con el eco apagado. Sin
  teclado, o con `--json`, dice qué flag lo arregla; y el rechazo del servidor por el token
  llega en castellano, nombrando `--setup-token`.
- `fundaia capacity` muestra la memoria en uso, que es sobre lo que la máquina dice que está
  llena; lo que prometen las filas se sigue viendo y ya no decide nada.

## v0.25.2 2026-09-10

### Auditoría de seguridad

- El token guardado en un perfil solo viaja al host para el que se guardó: `--url` o `FUNDAIA_URL`
  apuntando a otro host exige `--token` o `FUNDAIA_TOKEN`.
- `http://` se rechaza salvo en loopback (`FUNDAIA_INSECURE_HTTP=1` lo permite a sabiendas). La
  página del login solo se abre si está en la instancia a la que se entra; la espera tiene tope.
- `fundaia up` deja fuera archivos que son credenciales por nombre (`.env`, `.netrc`, `.ssh/`,
  `*.pem`, `*.key`, `id_*`), los enumera, y se niega a empaquetar el directorio personal o `/`.
- Todo lo que llega del servidor se sanea antes de imprimirse: un log conserva el color y pierde
  cualquier otra secuencia (portapapeles, título de ventana, cursor); nombres, mensajes y diffs
  pierden todas.
- `~/.config/fundaia` se crea `0700` y el archivo vuelve a ser `0600` en cada guardado, escrito
  al lado y renombrado encima.
- La autoactualización descomprime en un directorio propio (`0700`, nombre con nonce, fallo si ya
  existe) y escribe la copia nueva con `create_new`.

## v0.25.1 2026-09-08

- `fundaia disconnect` volvía a decir "could not read the answer" después de que el servidor ya
  hubiera desconectado: el binario esperaba un número de variables y el servidor siempre ha
  contestado con sus nombres. Ahora los lista.

## v0.25.0 2026-09-05

- `fundaia cancel <proyecto> <servicio>`: para el despliegue en curso (en cola, construyendo o
  arrancando) sin tener que desplegar otra cosa encima. `--deployment <n>` nombra uno concreto.
  Lo que estaba sirviendo sigue en pie; un despliegue que ya está en marcha no se cancela, para eso
  está `rollback`. Con `--json` responde con el despliegue y su pipeline, el mismo objeto que
  `deploy --json`.
- `fundaia history` y `fundaia watch` dibujan un despliegue cancelado como cancelado, en gris, y no
  como fallido o reemplazado.

## v0.24.0 2026-09-05

- `fundaia backups` imprime dónde está el remoto de las copias (*remoto*), o que están sólo en esa
  máquina, y cuando lo hay una columna por copia con si también está fuera: `sí`, `no` o `falló`.
  `--json` lleva `remote` en la página y `replicatedAt` y `replicationError` en cada copia.
- `fundaia backups new` avisa si la copia se hizo pero no se pudo subir al remoto, con el motivo.

## v0.23.0 2026-08-30

- `fundaia settings --sleep-after <minutos>`: cuánto tiempo sin peticiones espera un servicio antes
  de dormirse. Hasta ahora eran quince minutos para todos y ninguna superficie dejaba cambiarlo; el
  valor por defecto pasa a ocho horas (480). Cambiarlo no reinicia el contenedor: lo lee el barrido
  que duerme servicios, no podman.
- `fundaia service` imprime la ventana (*duerme tras 8 h sin tráfico*) en vez de decir sólo que
  duerme.

## v0.22.0 2026-08-28

- `fundaia new --template claude-code` acepta `--setup-token`, `--model` y `--effort`: el
  componente corre con la cuenta del token que pegas, no con la del servidor. Sin `--setup-token`
  sólo funciona para quien administra la instancia.
- `fundaia agent <proyecto> <servicio>` enseña con qué modelo y esfuerzo trabaja un Claude Code y
  si tiene token (nunca el token), y con `--model`, `--effort` o `--setup-token` lo cambia.
- `fundaia templates` dice, para Claude Code, qué modelos y esfuerzos hay y si el token es
  obligatorio para esta cuenta.

## v0.21.0 2026-08-17

### Desplegar código sin repositorio

`fundaia up` empaqueta el directorio en el que estás, lo sube y despliega. Es lo que hace `deploy`
para un servicio que sale de GitHub: cuando no hay repositorio que leer, el archivo que llega *es* el
push.

Empaqueta respetando `.gitignore` y `.fundaiaignore` (por si algo tiene que quedarse fuera del
despliegue sin quedarse fuera de git), y deja siempre fuera `.git` y `node_modules`. Los archivos
ocultos sí van: `.dockerignore`, `.npmrc` y `.env.example` los lee la construcción.

El servicio se crea con `fundaia new <proyecto> <nombre> --upload`, y `fundaia uploads` enseña lo que
se ha subido, con cuál se está construyendo ahora.

## v0.20.0 2026-08-14

### Una barra mientras se actualiza

`upgrade` decía "descargando…" y se callaba hasta que terminaba: varios megabytes sin una sola
señal, que en una conexión lenta es indistinguible de un tool colgado. Ahora la descarga se lee por
trozos y se dibuja (cuánto va, de cuánto, a qué velocidad y cuánto falta), y el tiempo que falta
sólo aparece cuando pasa del segundo, porque un contador que se pasa la descarga entera diciendo
"faltan 0s" es ruido con formato de dato.

La otra espera es la larga y no tiene tamaño: cuando el binario publicado no está a la vista, esto
compila el crate desde crates.io con `--quiet`, y son doscientas dependencias detrás de una pantalla
que no decía nada. Lleva un reloj.

Nada de esto se dibuja donde no hay nadie mirando: con `--json`, en una tubería o en CI la salida es
la de siempre.

## v0.19.1 2026-08-13

Las cursivas se leían con los asteriscos puestos: el renderizador entendía negrita y código y no
esto, que es lo tercero que usa un párrafo escrito a mano.

## v0.19.0 2026-08-13

### El changelog, dentro del binario

`fundaia changelog` cuenta qué trae cada versión, y por defecto la que estás ejecutando, que es la
pregunta que se hace después de que el tool se actualice solo a mitad de una tarde. Un número
(`fundaia changelog 0.15.0`) va a una, `--since` a lo que ha entrado desde la que tenías, `--all`
las recorre todas y `--json` las entrega como datos.

**Y un historial de lo que has ido corriendo**, que es una pregunta distinta de la anterior: el
changelog dice qué se publicó, `--history` dice qué había instalado *aquí* y desde cuándo. Se escribe
al arrancar, no al actualizar, porque un binario llega por tres caminos (`cargo install`,
`install.sh` y el auto-upgrade) y sólo uno de ellos pasa por el código que actualiza.

### `--no-color` ya apaga el color

No lo hacía, y `--json` tampoco apagaba el suyo: los escapes salían igual, también hacia la tubería
de un agente. La causa era una sola línea (el interruptor que se estaba usando gobierna otra cosa)
y estaba ahí desde el principio.

## v0.18.0 2026-08-13

**Esta versión no llegó a crates.io.** El crate no pasaba `cargo fmt --check` (nadie lo comprobaba
desde que el workflow se quedó sin minutos el 7 de agosto) y para cuando eso se arregló el número
ya era el 0.19.0. Lo de aquí abajo se publicó dentro de ella.

`canvas`: dónde está cada servicio en el plano del proyecto, y cómo moverlo, desde la terminal y
desde el servidor MCP.

Lo demás llegó acompañando a la plataforma: dominios que son del cliente, proyectos que se borran de
raíz en lugar de archivarse, `approvals` para los commits de quien no está en el espacio, `commit`
para leer el código que salió en un despliegue, y el almacenamiento medido en algo que significa
algo.

## v0.17.0 2026-08-05

`agent-activity`: qué se le está pidiendo al agente, no sólo lo que cuesta.

## v0.16.0 2026-08-05

`redeploy`, que construye otra vez el commit de un despliegue con las variables de hoy. Entre
`deploy`, que se lleva lo que haya caído en la rama, y `rollback`, que reutiliza la imagen y no
construye nada.

## v0.15.2 2026-08-05

El autofix, entero, en la terminal: `incidents` para lo que un servicio repite al fallar, `fix` para
pedir que lo arregle ahora, `incident` para anotar en qué quedó y `autofix` para configurarlo.

`status` pasa a decir la versión que está *en la máquina* y no sólo la que responde. Y el crate
volvió a pasar `cargo fmt --check`, que se le había escapado a la versión anterior.

## v0.15.1 2026-08-04

`sign-ins` y `sessions`: quién ha entrado en tu cuenta y desde dónde (los intentos fallidos incluidos,
que son la mitad que importa) y qué sesiones siguen abiertas ahora mismo.

## v0.15.0 2026-08-02

El crédito del agente: se paga por adelantado y `consumption` dice cuánto queda.

## v0.14.0 2026-08-02

`consumption`: lo que gasta el agente, en tokens y en dólares.

## v0.13.0 2026-08-02

`rename`, que es un cambio de contrato y no una etiqueta: las expresiones que nombran al servicio y
las direcciones internas que lo llaman se reescriben con él.

## v0.12.0 2026-08-02

Crear un servicio es pedir que arranque, así que `new` despliega. `--no-deploy` es para el servicio
que no puede levantar hasta que alguien escriba una variable que no hay forma de adivinar.

## v0.11.0 2026-08-01

La ficha de un servicio lleva el framework que se detectó, no la estrategia con la que se construye.

## v0.10.2 2026-08-01

`capabilities` dice lo que de verdad se le pregunta a un componente.

## v0.10.1 2026-08-01

Las variables públicas llegan al build, y todo lo que había entrado en la plataforma llega al CLI.

## v0.10.0 2026-08-01

`config` y `variables`: un ajuste o una variable, desde aquí hasta dentro del contenedor.

## v0.9.1 2026-08-01

`activity`: qué se ha hecho en un proyecto, a mano o con esta herramienta, que pasan por los mismos
servicios y por eso salen en la misma lista.

## v0.9.0 2026-08-01

`logs --step`: cada paso de un despliegue abre sus propios registros.

## v0.8.0 2026-08-01

La versión pensada para agentes, y la que más ha cambiado cómo se usa esto.

- **`--json`** (o `FUNDAIA_JSON=1`) es el contrato para programas: las lecturas contestan con los DTO
  del servidor, `logs` y `watch` emiten un objeto por línea, `deploy --json` espera y escribe
  exactamente un objeto, y un fallo es un objeto en stderr con el código de error del servidor.
- **Se actualiza sola mientras se usa.** Antes sólo avisaba si stderr era un terminal, lo que dejaba
  a cualquier script y a cualquier agente clavados para siempre en la versión con la que se
  instalaron. Dentro de CI no se toca el binario, porque una herramienta que cambia entre dos pasos
  de un pipeline es un fallo que no encuentra nadie.
- **Presupuestos de rendimiento en el pipeline**, porque un agente paga el arranque decenas de veces
  por tarea.

## v0.7.2 2026-07-31

Un stream ya no se corta a los sesenta segundos, y si se cae vuelve a conectarse.

## v0.7.1 2026-07-31

`watch`: lo que la plataforma va haciendo, en directo.

## v0.7.0 2026-07-31

`domains`, incluido apagar uno y que Cloudflare se entere.

## v0.6.0 2026-07-31

`volumes` y `backups`: copias de un volumen, y la vuelta atrás.

## v0.5.0 2026-07-31

Todo lo que hace la web, en la terminal.

## v0.4.0 2026-07-31

**La orden se llama `fundaia`.** Es una rotura y no hay compatibilidad hacia atrás: el binario
anterior tenía otro nombre y no se reemplaza solo.

## v0.3.3 2026-07-31

Queda escrito cómo se publica y cómo se actualiza a sí misma.

## v0.3.2 2026-07-31

Un servicio que la plataforma durmió deja de contarse como una caída.

## v0.3.1 2026-07-31

Se publica desde un push y no desde una etiqueta que alguien se acuerde de poner, y la herramienta
dice cuándo está vieja. Es la primera versión etiquetada: de las anteriores sólo queda el `git log`.
