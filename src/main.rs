mod vulkan;

use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;

fn main() {
    let mut smoke_test = false;
    let mut preferred_image_count = 3;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--smoke-test" {
            smoke_test = true;
        } else if arg == "--swapchain-images" {
            preferred_image_count = match args.next().as_deref().and_then(|s| s.to_str()) {
                Some("2") => 2,
                Some("3") => 3,
                _ => {
                    eprintln!("--swapchain-images requires 2 or 3");
                    std::process::exit(2);
                }
            };
        }
    }

    let sdl = sdl3::init().expect("Failed to initialize SDL");
    let video = sdl.video().expect("Failed to initialize SDL video");

    #[cfg(target_os = "macos")]
    sdl3::hint::set("SDL_VULKAN_LIBRARY", "/usr/local/lib/libvulkan.1.dylib");

    let mut window = video
        .window("Calico", 1280, 720)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .vulkan()
        .build()
        .expect("Failed to create the SDL Vulkan window");

    // SAFETY: Reverse declaration order keeps the window and SDL loader
    // alive through Vulkan teardown, including during panic unwinding.
    let mut vulkan = unsafe { vulkan::Vulkan::new(&window) };
    let mut events = sdl
        .event_pump()
        .expect("Failed to create the SDL event pump");
    let mut previous_size = None;
    loop {
        if events.poll_iter().any(should_quit) {
            assert!(
                !smoke_test,
                "Smoke test interrupted before resize completed"
            );
            return;
        }

        let size = window.size_in_pixels();
        if window.is_minimized() || size.0 == 0 || size.1 == 0 {
            assert!(!smoke_test, "Smoke-test window unavailable");
            previous_size = None;
            continue;
        }

        let before_resize = previous_size;
        if previous_size != Some(size) {
            previous_size = vulkan
                .recreate_swapchain(size, preferred_image_count)
                .then_some(size);
        }

        if smoke_test {
            assert_eq!(
                previous_size,
                Some(size),
                "Smoke-test swapchain unavailable"
            );
            if before_resize.is_some() {
                assert_ne!(before_resize, Some(size), "Window did not resize");
                return;
            }
            window.set_size(800, 600).expect("Smoke-test resize failed");
            assert!(window.sync(), "Smoke-test resize timed out");
        }
    }
}

fn should_quit(event: Event) -> bool {
    matches!(
        event,
        Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::CloseRequested,
                ..
            }
            | Event::KeyDown {
                keycode: Some(Keycode::Escape),
                ..
            }
    )
}
