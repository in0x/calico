use crate::vulkan::PresentationFrame;
use ash::vk::{self, AccessFlags2 as Access, PipelineStageFlags2 as Stage};

/// The command buffer is recording outside a rendering instance. The caller
/// waits for acquisition at COLOR_ATTACHMENT_OUTPUT before using this image.
pub unsafe fn record_clear(
    device: &ash::Device,
    commands: vk::CommandBuffer,
    presentation: &PresentationFrame<'_>,
    clear_color: [f32; 4],
) {
    let image = vk::ImageMemoryBarrier2::default()
        .image(presentation.target.image)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
        );
    // Discard the previous contents, but order the transition after acquisition.
    let to_color = [image
        .src_stage_mask(Stage::COLOR_ATTACHMENT_OUTPUT)
        .dst_stage_mask(Stage::COLOR_ATTACHMENT_OUTPUT)
        .dst_access_mask(Access::COLOR_ATTACHMENT_WRITE)
        .old_layout(vk::ImageLayout::UNDEFINED)
        .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
    let color = [vk::RenderingAttachmentInfo::default()
        .image_view(presentation.target.view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue {
            color: vk::ClearColorValue {
                float32: clear_color,
            },
        })];
    let rendering = vk::RenderingInfo::default()
        .render_area(vk::Rect2D::default().extent(presentation.extent))
        .layer_count(1)
        .color_attachments(&color);
    let to_present = [image
        .src_stage_mask(Stage::COLOR_ATTACHMENT_OUTPUT)
        .src_access_mask(Access::COLOR_ATTACHMENT_WRITE)
        .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
    unsafe {
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().image_memory_barriers(&to_color),
        );
        device.cmd_begin_rendering(commands, &rendering);
        device.cmd_end_rendering(commands);
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().image_memory_barriers(&to_present),
        );
    }
}
