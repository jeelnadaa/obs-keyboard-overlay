use reyna_core::{input::Input, *};
use std::{path::PathBuf, time::Instant};
fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let config = Config {
        theme: std::env::args()
            .nth(2)
            .unwrap_or_else(|| "reyna-chibi".into()),
        ..Config::default()
    };
    let mut renderer = Renderer::new(root, &config).unwrap();
    renderer.set_output_width(1024);
    let mut input = Input::default();
    for _ in 0..9 {
        input.button(0, true, Instant::now());
        input.button(0, false, Instant::now());
    }
    input.key(0x11, true, Instant::now());
    for _ in 0..18 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        renderer.draw(&config, &mut input, [0.5; 2]);
    }
    renderer
        .frame
        .save_png(std::env::args().nth(1).expect("Output PNG path"))
        .unwrap();
}
