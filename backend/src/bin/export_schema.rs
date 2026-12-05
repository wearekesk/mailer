//! Print the GraphQL SDL, or write it to the path given as the first argument.
//! `cargo run --bin export_schema -- ../frontend/schema.graphql`

fn main() -> std::io::Result<()> {
    let sdl = mailer::graphql::sdl();
    match std::env::args().nth(1) {
        Some(path) => std::fs::write(path, sdl),
        None => {
            print!("{sdl}");
            Ok(())
        }
    }
}
