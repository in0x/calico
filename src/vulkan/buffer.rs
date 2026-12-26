use super::{GraphicsDevice, Vulkan};
use ash::vk::{self, BufferUsageFlags as Usage};
use gpu_allocator::{
    MemoryLocation,
    vulkan::{Allocation, AllocationCreateDesc, AllocationScheme},
};

struct Buffer {
    handle: vk::Buffer,
    allocation: Allocation,
}

impl GraphicsDevice {
    fn create_buffer(
        &mut self,
        name: &str,
        size: vk::DeviceSize,
        usage: Usage,
        location: MemoryLocation,
    ) -> Result<Buffer, String> {
        let allocator = self.allocator.as_mut().unwrap();
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let handle = unsafe { self.device.create_buffer(&info, None) }
            .map_err(|error| format!("Failed to create {name}: {error:?}"))?;
        let requirements = unsafe { self.device.get_buffer_memory_requirements(handle) };
        let allocation = allocator
            .allocate(&AllocationCreateDesc {
                name,
                requirements,
                location,
                linear: true,
                allocation_scheme: AllocationScheme::GpuAllocatorManaged,
            })
            .map_err(|error| {
                unsafe { self.device.destroy_buffer(handle, None) };
                format!("Failed to allocate memory for {name}: {error}")
            })?;

        // The memory block may back several buffers. Bind just this allocation's range.
        let result = unsafe {
            self.device
                .bind_buffer_memory(handle, allocation.memory(), allocation.offset())
        };
        let buffer = Buffer { handle, allocation };
        if let Err(error) = result {
            self.destroy_buffer(buffer);
            return Err(format!("Failed to bind memory for {name}: {error:?}"));
        }
        Ok(buffer)
    }

    fn destroy_buffer(&mut self, buffer: Buffer) {
        unsafe { self.device.destroy_buffer(buffer.handle, None) };
        self.allocator
            .as_mut()
            .unwrap()
            .free(buffer.allocation)
            .expect("Failed to free buffer memory");
    }
}

impl Vulkan {
    pub fn smoke_test_buffers(
        &mut self,
        vertex_bytes: vk::DeviceSize,
        index_bytes: vk::DeviceSize,
    ) {
        let graphics = self.graphics.as_mut().unwrap();
        let indices = graphics
            .create_buffer(
                "triangle indices",
                index_bytes,
                Usage::TRANSFER_DST | Usage::INDEX_BUFFER,
                MemoryLocation::GpuOnly,
            )
            .unwrap_or_else(|error| panic!("{error}"));
        let vertices = match graphics.create_buffer(
            "triangle vertices",
            vertex_bytes,
            Usage::TRANSFER_DST | Usage::SHADER_DEVICE_ADDRESS,
            MemoryLocation::GpuOnly,
        ) {
            Ok(buffer) => buffer,
            Err(error) => {
                graphics.destroy_buffer(indices);
                panic!("{error}");
            }
        };
        let staging = match graphics.create_buffer(
            "triangle staging",
            vertex_bytes + index_bytes,
            Usage::TRANSFER_SRC,
            MemoryLocation::CpuToGpu,
        ) {
            Ok(buffer) => buffer,
            Err(error) => {
                graphics.destroy_buffer(vertices);
                graphics.destroy_buffer(indices);
                panic!("{error}");
            }
        };
        let info = vk::BufferDeviceAddressInfo::default().buffer(vertices.handle);
        let address = unsafe { graphics.device.get_buffer_device_address(&info) };
        let mapped = staging.allocation.mapped_ptr().is_some();

        // No commands reference these buffers, so they can be released immediately.
        graphics.destroy_buffer(staging);
        graphics.destroy_buffer(vertices);
        graphics.destroy_buffer(indices);

        assert_ne!(address, 0, "Vertex buffer has a null device address");
        assert!(mapped, "Staging buffer is not mapped");
        let report = graphics.allocator.as_ref().unwrap().generate_report();
        assert!(
            report.allocations.is_empty(),
            "Leaked buffer memory: {report:?}"
        );
    }
}
