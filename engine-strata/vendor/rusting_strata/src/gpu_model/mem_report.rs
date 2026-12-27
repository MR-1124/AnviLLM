use super::GpuModel;

impl<'a> GpuModel<'a> {
    /// Host memory the model keeps, for the debug line: (built tensors, system-prompt stash, parked).
    pub fn host_memory(&self) -> (usize, usize, usize) {
        let (mut stash, mut parked) = (0usize, 0usize);
        for q in self.parts() {
            if let Some(s) = &q.sys {
                stash += s.0.iter().map(Vec::len).sum::<usize>();
            }
            parked += q.parked.iter().map(|p| p.bytes()).sum::<usize>();
        }
        (self.m.w.heap_bytes(), stash, parked)
    }
}
