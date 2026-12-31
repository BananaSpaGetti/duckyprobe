// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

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
  let dark = null
  const look = () => {
    const now = document.documentElement.classList.contains("dark")
    if (now !== dark) window.duckyprobe.call("theme", (dark = now)).catch(() => {})
  }
  document.addEventListener("DOMContentLoaded", () => {
    look()
    new MutationObserver(look).observe(document.documentElement, { attributes: true, attributeFilter: ["class"] })
  })
})()
