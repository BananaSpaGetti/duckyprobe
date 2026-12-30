(() => {
  if (window.top !== window) return
  const waiting = new Map()
  let last = 0
  window.duckyprobe = {
    version: "VERSION",
    call: (ask, value = null) =>
      new Promise((good, bad) => {
        waiting.set(++last, [good, bad])
        window.ipc.postMessage(JSON.stringify({ id: last, ask, value }))
      }),
    hear: (id, fine, value) => {
      const [good, bad] = waiting.get(id) ?? []
      waiting.delete(id)
      if (fine) good?.(value)
      else bad?.(new Error(value))
    },
  }
})()
