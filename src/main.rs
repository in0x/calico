mod vulkan;

use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;

fn main() {
    let sdl = sdl3::init().expect("Failed to initialize SDL");
    let video = sdl.video().expect("Failed to initialize SDL video");

    #[cfg(target_os = "macos")]
    sdl3::hint::set("SDL_VULKAN_LIBRARY", "/usr/local/lib/libvulkan.1.dylib");

    let window = video
        .window("Calico", 1280, 720)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .vulkan()
        .build()
        .expect("Failed to create the SDL Vulkan window");

    // SAFETY: Reverse declaration order keeps the window and SDL loader
    // alive through Vulkan teardown, including during panic unwinding.
    let _vulkan = unsafe { vulkan::Vulkan::new(&window) };
    let mut events = sdl
        .event_pump()
        .expect("Failed to create the SDL event pump");
    if std::env::args_os().any(|arg| arg == "--smoke-test") {
        sdl.event()
            .expect("Failed to initialize SDL events")
            .push_event(Event::Quit { timestamp: 0 })
            .expect("Failed to queue the smoke-test quit event");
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
}
