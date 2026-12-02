import { afterEach, describe, expect, it, vi } from 'vitest'
import { copyText } from './clipboard'

afterEach(() => {
  vi.unstubAllGlobals()
  Reflect.deleteProperty(document, 'execCommand')
})

function stubExecCommand(result: boolean) {
  const copied: string[] = []
  Object.defineProperty(document, 'execCommand', {
    configurable: true,
    value: vi.fn(() => {
      copied.push((document.activeElement as HTMLTextAreaElement).value)
      return result
    }),
  })
  return copied
}

describe('copyText', () => {
  it('uses the Clipboard API', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { clipboard: { writeText } })
    await copyText('https://carddav.example/dav')
    expect(writeText).toHaveBeenCalledWith('https://carddav.example/dav')
  })

  it('falls back to a selected textarea when the Clipboard API refuses', async () => {
    vi.stubGlobal('navigator', { clipboard: { writeText: vi.fn().mockRejectedValue(new Error('denied')) } })
    const copied = stubExecCommand(true)
    await copyText('recovery codes')
    expect(copied).toEqual(['recovery codes'])
    expect(document.querySelector('textarea')).toBeNull()
  })

  it('rejects when nothing copies', async () => {
    vi.stubGlobal('navigator', {})
    stubExecCommand(false)
    await expect(copyText('x')).rejects.toThrow('did not copy')
    expect(document.querySelector('textarea')).toBeNull()
  })
})
