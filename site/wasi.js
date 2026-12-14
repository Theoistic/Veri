// Only the five WASI imports used by browser_host. No files, host clock,
// network, environment variables or other capabilities are provided.
export async function run(bytes, source) {
  const input = new TextEncoder().encode(source);
  let pos = 0;
  const decoder = new TextDecoder();
  let output = "";
  const exit = {};
  const view = () => new DataView(instance.exports.memory.buffer);
  const wasi = {
    environ_sizes_get(count, size) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return 0;
    },
    environ_get() { return 0; },
    fd_read(fd, iov, count, result) {
      if (fd !== 0) return 8;
      const memory = view();
      const start = pos;
      for (let i = 0; i < count && pos < input.length; ++i, iov += 8) {
        const size = Math.min(input.length - pos, memory.getUint32(iov + 4, true));
        new Uint8Array(memory.buffer, memory.getUint32(iov, true), size)
          .set(input.subarray(pos, pos + size));
        pos += size;
      }
      memory.setUint32(result, pos - start, true);
      return 0;
    },
    fd_write(fd, iov, count, result) {
      if (fd !== 1 && fd !== 2) return 8;
      const memory = view();
      let total = 0;
      for (let i = 0; i < count; ++i, iov += 8) {
        const size = memory.getUint32(iov + 4, true);
        const chunk = new Uint8Array(memory.buffer, memory.getUint32(iov, true), size);
        output += decoder.decode(chunk, { stream: true });
        total += size;
      }
      memory.setUint32(result, total, true);
      return 0;
    },
    proc_exit(code) {
      if (code !== 0) throw Error("Interpreter stopped");
      throw exit;
    }
  };
  const module = bytes instanceof WebAssembly.Module ? bytes : await WebAssembly.compile(bytes);
  const instance = await WebAssembly.instantiate(module, {wasi_snapshot_preview1: wasi});
  try {
    instance.exports._start();
  } catch (error) {
    if (error !== exit) throw error;
  }
  output += decoder.decode();
  const split = output.indexOf("\n");
  if (split < 0) throw Error("Missing interpreter report");
  return {report: JSON.parse(output.slice(0, split)), text: output.slice(split + 1)};
}
