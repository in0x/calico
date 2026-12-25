use std::time::{Duration, Instant};

use super::{GraphicsDevice, GraphicsQueue, Swapchain, Vulkan};
use ash::vk::{self, PipelineStageFlags2 as Stage, TaggedStructure};

#[derive(Default)]
pub struct FrameSlot {
    pool: vk::CommandPool,
    commands: Vec<vk::CommandBuffer>,
    next_command: usize,
    pub(super) acquired: vk::Semaphore,
    last_use: u64,
}

impl GraphicsDevice {
    pub(super) fn create_frame_resources(&mut self) {
        // Store each handle as we go so Drop also covers partial initialization.
        let mut timeline =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        self.queue.timeline = unsafe {
            let info = vk::SemaphoreCreateInfo::default().extend(&mut timeline);
            self.device.create_semaphore(&info, None)
        }
        .expect("Failed to create graphics timeline");

        for slot in &mut self.slots {
            let pool =
                vk::CommandPoolCreateInfo::default().queue_family_index(self.queue_family_index);
            slot.pool = unsafe { self.device.create_command_pool(&pool, None) }
                .expect("Failed to create frame command pool");
            slot.acquired = unsafe {
                self.device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
            }
            .expect("Failed to create acquisition semaphore");
        }
    }

    pub(super) fn destroy_frame_resources(&self) {
        unsafe {
            for slot in &self.slots {
                self.device.destroy_semaphore(slot.acquired, None);
                self.device.destroy_command_pool(slot.pool, None);
            }
            self.device.destroy_semaphore(self.queue.timeline, None);
        }
    }
}

impl Vulkan {
    pub fn wait_for_frame_slot(&mut self) {
        let graphics = self.graphics.as_mut().unwrap();
        let index = graphics.next_slot;
        let slot = &mut graphics.slots[index];
        if slot.last_use == 0 {
            return;
        }

        let queue = &graphics.queue;
        let timelines = [queue.timeline];
        let values = [slot.last_use];
        let wait = vk::SemaphoreWaitInfo::default()
            .semaphores(&timelines)
            .values(&values);
        let start = Instant::now();
        let mut previous = None;
        let mut last_progress = start;
        loop {
            match unsafe { graphics.device.wait_semaphores(&wait, 1_000_000_000) } {
                Ok(()) => {
                    // Completion covers both the command pool and the acquire wait.
                    slot.last_use = 0;
                    return;
                }
                Err(vk::Result::TIMEOUT) => {}
                Err(error) => panic!("Failed to wait for frame slot {index}: {error:?}"),
            }

            let completed = unsafe { graphics.device.get_semaphore_counter_value(queue.timeline) }
                .expect("Failed to query graphics timeline after timeout");
            let now = Instant::now();
            if previous != Some(completed) {
                previous = Some(completed);
                last_progress = now;
            }
            let elapsed = now.duration_since(start).as_millis();
            let stalled = now.duration_since(last_progress);
            eprintln!(
                "GPU wait timed out after {elapsed} ms: frame slot {index}, waiting for {}, completed {completed}, latest submission {}",
                slot.last_use, queue.last_submission
            );
            if completed < slot.last_use && stalled >= Duration::from_secs(5) {
                panic!(
                    "No graphics timeline progress for {} ms while waiting for frame slot {index} (completed {completed}, required {})",
                    stalled.as_millis(),
                    slot.last_use
                );
            }
        }
    }

    /// # Safety
    /// Keep the slot and queue in place. Their handles belong to this device
    /// and teardown relies on that association.
    pub unsafe fn begin_frame(
        &mut self,
    ) -> (&ash::Device, &mut FrameSlot, &mut GraphicsQueue, &Swapchain) {
        let graphics = self.graphics.as_mut().unwrap();
        let device = &graphics.device;
        let index = graphics.next_slot;
        // Earlier submissions still use this slot if acquisition later fails.
        graphics.next_slot = (index + 1) % graphics.slots.len();
        let slot = &mut graphics.slots[index];

        assert_eq!(
            slot.last_use, 0,
            "Wait for the frame slot before resetting its pool"
        );
        unsafe { device.reset_command_pool(slot.pool, vk::CommandPoolResetFlags::empty()) }
            .expect("Failed to reset frame command pool");
        slot.next_command = 0;
        (device, slot, &mut graphics.queue, &graphics.swapchain)
    }
}

impl FrameSlot {
    /// # Safety
    /// Use the device that owns this slot's command pool.
    pub unsafe fn command_buffer(&mut self, device: &ash::Device) -> vk::CommandBuffer {
        if self.next_command == self.commands.len() {
            let allocation = vk::CommandBufferAllocateInfo::default()
                .command_pool(self.pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1);
            let commands = unsafe { device.allocate_command_buffers(&allocation) }
                .expect("Failed to allocate frame command buffer")[0];
            self.commands.push(commands);
        }
        let commands = self.commands[self.next_command];
        self.next_command += 1;
        commands
    }
}

impl GraphicsQueue {
    /// # Safety
    /// Use the queue's device and submit executable buffers from the given slot.
    /// Wait for acquisition on first image use and signal render_finished
    /// after the final transition to PRESENT_SRC_KHR.
    pub unsafe fn submit(
        &mut self,
        device: &ash::Device,
        slot: &mut FrameSlot,
        waits: &[vk::SemaphoreSubmitInfo<'_>],
        commands: &[vk::CommandBufferSubmitInfo<'_>],
        signal: Option<vk::SemaphoreSubmitInfo<'_>>,
    ) {
        let next = self.last_submission + 1;
        let completion = vk::SemaphoreSubmitInfo::default()
            .semaphore(self.timeline)
            .value(next)
            .stage_mask(Stage::ALL_COMMANDS);
        let signals: &[_] = match signal {
            Some(signal) => &[completion, signal],
            None => &[completion],
        };
        let submit = vk::SubmitInfo2::default()
            .wait_semaphore_infos(waits)
            .command_buffer_infos(commands)
            .signal_semaphore_infos(signals);
        unsafe { device.queue_submit2(self.handle, &[submit], vk::Fence::null()) }
            .expect("vkQueueSubmit2 failed");
        slot.last_use = next;
        self.last_submission = next;
    }
}
