/**
 * Copies `text` to the clipboard, replacing vue-clipboard2's `this.$copyText(text)`. It uses the
 * Clipboard API, and a hidden textarea with `execCommand('copy')` where that is missing or refused
 * (plain-http hosts other than localhost). Rejects when neither works.
 */
export async function copyText(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text)
      return
    } catch {
      // Fall through to the textarea.
    }
  }
  const textarea = document.createElement('textarea')
  textarea.value = text
  textarea.setAttribute('readonly', '')
  textarea.style.position = 'fixed'
  textarea.style.opacity = '0'
  document.body.append(textarea)
  textarea.focus()
  textarea.select()
  let copied = false
  try {
    copied = document.execCommand('copy')
  } finally {
    textarea.remove()
  }
  if (!copied) {
    throw new Error('The browser did not copy the text to the clipboard.')
  }
}
