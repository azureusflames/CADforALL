//! Growable vertex buffer.

use eframe::wgpu;
pub struct DynBuffer {
    label: &'static str,
    buffer: Option<wgpu::Buffer>,
    capacity: u64,
    pub count: u32,
}

impl DynBuffer {
    pub fn new(label: &'static str) -> Self {
        Self { label, buffer: None, capacity: 0, count: 0 }
    }

    /// Upload vertices, growing the buffer (power of two) when needed.
    pub fn upload<T: bytemuck::Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[T]) {
        self.count = data.len() as u32;
        if data.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(data);
        let needed = bytes.len() as u64;
        if self.buffer.is_none() || needed > self.capacity {
            let cap = needed.next_power_of_two().max(4096);
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: cap,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.capacity = cap;
        }
        if let Some(b) = &self.buffer {
            queue.write_buffer(b, 0, bytes);
        }
    }

    /// The GPU buffer when it holds vertices.
    pub fn buffer(&self) -> Option<&wgpu::Buffer> {
        self.buffer.as_ref().filter(|_| self.count > 0)
    }

    /// Bind and draw all vertices (no-op when empty).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let (Some(b), true) = (&self.buffer, self.count > 0) {
            pass.set_vertex_buffer(0, b.slice(..));
            pass.draw(0..self.count, 0..1);
        }
    }
}
