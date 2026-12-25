use anyhow::Result;
use clap::Subcommand;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{CanvasNode, CanvasPlacement};
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::theme;

#[derive(Subcommand)]
pub enum CanvasCommand {
    /// Where every service sits, with its coordinates.
    ///
    /// The coordinates are what `move` takes back, so this is the command to
    /// run before arranging anything by hand.
    Show {
        project: String,

        /// Draw it as well as list it.
        #[arg(long)]
        map: bool,
    },

    /// Put one service somewhere, in canvas units.
    ///
    /// x runs to the right and y downwards, the first column sits at 80, and a
    /// node is 208 wide by 76 tall, so 300 apart horizontally and 130
    /// vertically is what the automatic arrangements leave between two of them.
    /// Positions are snapped to the same 8-unit grid a drag snaps to.
    Move {
        project: String,
        service: String,

        #[arg(long, allow_negative_numbers = true)]
        x: i64,

        #[arg(long, allow_negative_numbers = true)]
        y: i64,
    },

    /// Lay the whole project out again, overwriting every position in it.
    ///
    /// `layered` reads the arrows and puts what a service depends on to its
    /// left, which is how the picture is meant to be read. `grid` ignores them
    /// and lines everything up in creation order, for a canvas that has been
    /// dragged into a heap.
    Arrange {
        project: String,

        #[arg(long, default_value = "layered", value_parser = ["layered", "grid"])]
        layout: String,
    },
}

pub async fn run(client: &ApiClient, command: CanvasCommand, format: Format) -> Result<()> {
    match command {
        CanvasCommand::Show { project, map } => canvas(client, &project, map, format).await,
        CanvasCommand::Move {
            project,
            service,
            x,
            y,
        } => move_on_canvas(client, &project, &service, x, y, format).await,
        CanvasCommand::Arrange { project, layout } => {
            arrange_canvas(client, &project, &layout, format).await
        }
    }
}

pub async fn canvas(
    client: &ApiClient,
    project_reference: &str,
    map: bool,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let view = client.canvas(&project.id).await?;

    if format.answered_in_json(&view) {
        return Ok(());
    }

    if view.nodes.is_empty() {
        println!("`{}` todavía no tiene servicios.", project.name);
        return Ok(());
    }

    if map {
        for line in sketch(&view.nodes) {
            println!("{}", line.style(theme::muted()));
        }
        println!();
    }

    let mut table = Table::new(&["servicio", "x", "y", "depende de"]);

    for node in &view.nodes {
        let dependencies: Vec<String> = view
            .edges
            .iter()
            .filter(|arrow| arrow.from_service_id == node.service_id)
            .map(|arrow| arrow.to.clone())
            .collect();

        table.push(vec![
            Cell::styled(node.name.clone(), theme::strong()),
            Cell::plain(node.x.to_string()),
            Cell::plain(node.y.to_string()),
            Cell::styled(
                if dependencies.is_empty() {
                    String::new()
                } else {
                    dependencies.join(", ")
                },
                theme::muted(),
            ),
        ]);
    }

    table.print();
    Ok(())
}

const SKETCH_WIDTH: usize = 72;

const SKETCH_HEIGHT: usize = 14;

fn sketch(nodes: &[CanvasNode]) -> Vec<String> {
    let left = nodes.iter().map(|node| node.x).min().unwrap_or(0);
    let right = nodes.iter().map(|node| node.x).max().unwrap_or(0);
    let top = nodes.iter().map(|node| node.y).min().unwrap_or(0);
    let bottom = nodes.iter().map(|node| node.y).max().unwrap_or(0);

    let label_width = 12;
    let mut grid = vec![vec![' '; SKETCH_WIDTH]; SKETCH_HEIGHT];

    for node in nodes {
        let label = truncate(&node.slug, label_width);
        let column = scaled(
            node.x - left,
            right - left,
            SKETCH_WIDTH - label.chars().count(),
        );
        let row = scaled(node.y - top, bottom - top, SKETCH_HEIGHT - 1);
        place(&mut grid, row, column, &label);
    }

    grid.into_iter()
        .map(|row| row.into_iter().collect::<String>().trim_end().to_owned())
        .filter(|row| !row.is_empty())
        .collect()
}

fn scaled(offset: i64, span: i64, cells: usize) -> usize {
    if span <= 0 || cells == 0 {
        return 0;
    }

    let ratio = offset as f64 / span as f64;
    (ratio * cells as f64).round() as usize
}

fn place(grid: &mut [Vec<char>], row: usize, column: usize, label: &str) {
    let width = label.chars().count();

    for line in grid.iter_mut().skip(row) {
        for candidate in column..=line.len().saturating_sub(width) {
            let free = line[candidate..candidate + width]
                .iter()
                .all(|cell| *cell == ' ');
            let margin_free = candidate == 0 || line[candidate - 1] == ' ';

            if free && margin_free {
                for (offset, letter) in label.chars().enumerate() {
                    line[candidate + offset] = letter;
                }
                return;
            }
        }
    }
}

pub async fn move_on_canvas(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    x: i64,
    y: i64,
    format: Format,
) -> Result<()> {
    let (project, service) = client.locate(project_reference, service_reference).await?;

    let view = client
        .place_on_canvas(
            &project.id,
            &[CanvasPlacement {
                service_id: service.service_id.clone(),
                x,
                y,
            }],
        )
        .await?;

    if format.answered_in_json(&view) {
        return Ok(());
    }

    let placed = view
        .nodes
        .iter()
        .find(|node| node.service_id == service.service_id);

    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
        match placed {
            Some(node) => format!("({}, {})", node.x, node.y)
                .style(theme::muted())
                .to_string(),
            None => String::new(),
        },
    );

    Ok(())
}

pub async fn arrange_canvas(
    client: &ApiClient,
    project_reference: &str,
    layout: &str,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let view = client.arrange_canvas(&project.id, layout).await?;

    if format.answered_in_json(&view) {
        return Ok(());
    }

    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        project.name.style(theme::strong()),
        format!("{} servicios, en {}", view.nodes.len(), layout).style(theme::muted()),
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(slug: &str, x: i64, y: i64) -> CanvasNode {
        CanvasNode {
            service_id: format!("svc_{slug}"),
            service_environment_id: format!("sve_{slug}"),
            name: slug.to_owned(),
            slug: slug.to_owned(),
            kind: "application".to_owned(),
            state: "active".to_owned(),
            x,
            y,
        }
    }

    #[test]
    fn it_should_draw_the_leftmost_service_against_the_left_margin() {
        let drawn = sketch(&[node("db", 80, 80), node("api", 380, 80)]);
        assert!(drawn[0].starts_with("db"));
    }

    #[test]
    fn it_should_draw_a_service_further_right_further_right() {
        let drawn = sketch(&[node("db", 80, 80), node("api", 380, 80)]);
        assert!(drawn[0].find("api") > drawn[0].find("db"));
    }

    #[test]
    fn it_should_draw_a_service_further_down_on_a_later_line() {
        let drawn = sketch(&[node("db", 80, 80), node("api", 80, 500)]);
        assert!(drawn.len() > 1);
    }

    #[test]
    fn it_should_draw_both_of_two_services_at_the_same_point() {
        let drawn = sketch(&[node("db", 80, 80), node("api", 80, 80)]);
        assert!(drawn.concat().contains("db") && drawn.concat().contains("api"));
    }

    #[test]
    fn it_should_put_a_lone_service_in_the_first_cell() {
        assert_eq!(scaled(0, 0, 40), 0);
    }
}
