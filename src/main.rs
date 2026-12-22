mod vulkan;

use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;
use std::process::ExitCode;

fn main() -> ExitCode {
    run().map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS)
}

fn run() -> Result<(), ()> {
    let sdl = sdl3::init().map_err(|e| eprintln!("Initialize SDL: {e}"))?;
    let video = sdl
        .video()
        .map_err(|e| eprintln!("Initialize video: {e}"))?;

    #[cfg(target_os = "macos")]
    sdl3::hint::set("SDL_VULKAN_LIBRARY", "/usr/local/lib/libvulkan.1.dylib");

    let window = video
        .window("Calico", 1280, 720)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .vulkan()
        .build()
        .map_err(|e| eprintln!("Create window: {e}"))?;
    // SAFETY: Locals drop in reverse declaration order, so Vulkan is torn
    // down before the window releases SDL's Vulkan loader, even on early return.
    let _vulkan = unsafe { vulkan::Vulkan::new(&window) }?;
    let mut events = sdl
        .event_pump()
        .map_err(|e| eprintln!("Create event pump: {e}"))?;
    if std::env::args_os().any(|arg| arg == "--smoke-test") {
        sdl.event()
            .map_err(|e| eprintln!("Initialize events: {e}"))?
            .push_event(Event::Quit { timestamp: 0 })
            .map_err(|e| eprintln!("Queue quit event: {e}"))?;
    }

    'running: loop {
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::Window {
                    win_event: WindowEvent::CloseRequested,
                    ..
                }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => break 'running,
                _ => {}
            }
        }
    }
    Ok(())
}
