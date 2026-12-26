mod clear;
mod mesh;
mod shader;
mod vulkan;

use ash::vk::{self, PipelineStageFlags2 as Stage};
use vulkan::{AcquireError, PresentResult};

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
    if smoke_test {
        vulkan.smoke_test_buffers(
            size_of::<[mesh::Vertex; 3]>() as u64,
            size_of::<[u16; 3]>() as u64,
        );
    }
    let mut events = sdl
        .event_pump()
        .expect("Failed to create the SDL event pump");
    let mut previous_size = None;
    let mut presented = 0;
    let mut restore_requested = false;
    let smoke_start = std::time::Instant::now();
    loop {
        // Sample input after any backpressure from the previous use of this slot.
        vulkan.wait_for_frame_slot();
        if events.poll_iter().any(should_quit) {
            assert!(!smoke_test, "Smoke test interrupted");
            return;
        }

        if smoke_test {
            assert!(
                smoke_start.elapsed().as_secs() < 30,
                "Smoke test timed out after {presented} frames"
            );
        }
        let size = window.size_in_pixels();
        if window.is_minimized() || size.0 == 0 || size.1 == 0 {
            previous_size = None;
            if smoke_test && presented == 8 && window.is_minimized() && !restore_requested {
                assert!(window.restore(), "Smoke-test restore failed");
                restore_requested = true;
            }
            continue;
        }

        if previous_size != Some(size) {
            if !vulkan.recreate_swapchain(size, preferred_image_count) {
                previous_size = None;
                continue;
            }
            previous_size = Some(size);
        }

        // Use the slot and queue in place with their owning device.
        let (device, slot, queue, swapchain) = unsafe { vulkan.begin_frame() };
        // The clear submission consumes this slot's acquisition semaphore.
        let presentation = match unsafe { swapchain.acquire(slot) } {
            Ok(presentation) => presentation,
            Err(AcquireError::OutOfDate) => {
                previous_size = None;
                continue;
            }
            Err(AcquireError::Timeout) => continue,
        };

        let commands = unsafe { slot.command_buffer(device) };
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        unsafe {
            device
                .begin_command_buffer(commands, &begin)
                .expect("vkBeginCommandBuffer failed");
            clear::record_clear(device, commands, &presentation, [0.04, 0.12, 0.24, 1.0]);
            device
                .end_command_buffer(commands)
                .expect("vkEndCommandBuffer failed");
        }

        // This batch both first touches the acquired image and prepares it for presentation.
        let acquired = vk::SemaphoreSubmitInfo::default()
            .semaphore(presentation.acquired)
            .stage_mask(Stage::COLOR_ATTACHMENT_OUTPUT);
        let batch = vk::CommandBufferSubmitInfo::default().command_buffer(commands);
        let finished = vk::SemaphoreSubmitInfo::default()
            .semaphore(presentation.target.render_finished)
            .stage_mask(Stage::ALL_COMMANDS);
        unsafe { queue.submit(device, slot, &[acquired], &[batch], Some(finished)) };

        match unsafe { presentation.present(queue) } {
            PresentResult::OutOfDate => {
                previous_size = None;
                continue;
            }
            PresentResult::Presented { recreate } => {
                if recreate {
                    previous_size = None;
                }
            }
        }

        if smoke_test {
            presented += 1;
            // Exercise both slots twice at each size and again after restore.
            match presented {
                4 => {
                    window.set_size(800, 600).expect("Smoke-test resize failed");
                    assert!(window.sync(), "Smoke-test resize timed out");
                    assert_ne!(window.size_in_pixels(), size, "Window did not resize");
                }
                8 => {
                    assert!(
                        window.minimize() && window.sync(),
                        "Smoke-test minimize failed"
                    );
                    assert!(window.is_minimized(), "Window did not minimize");
                }
                12 => {
                    assert!(restore_requested, "Smoke test missed the minimized state");
                    return;
                }
                _ => {}
            }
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
