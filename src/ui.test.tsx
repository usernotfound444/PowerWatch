// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { useState } from 'react'
import { Gauge, Modal, Toggle } from './ui'

afterEach(cleanup)
function ToggleHarness() {
  const [enabled, setEnabled] = useState(false)
  return <Toggle label="Background monitoring" checked={enabled} onChange={setEnabled} />
}
describe('interactive controls', () => {
  it('updates a controlled monitoring preference', () => {
    render(<ToggleHarness />)
    const input = screen.getByRole('checkbox') as HTMLInputElement
    expect(input.checked).toBe(false)
    fireEvent.click(input)
    expect(input.checked).toBe(true)
    fireEvent.click(input)
    expect(input.checked).toBe(false)
  })
  it('shows an unavailable battery reading without inventing a value', () => {
    const result = render(<Gauge value={null} charging={false} />)
    expect(result.container.textContent).toContain('—')
    expect(result.container.textContent).not.toContain('0%')
  })
  it('allows a destructive confirmation to be cancelled', () => {
    let closed = false
    render(<Modal title="Delete history?" onClose={() => { closed = true }} action={<button>Delete</button>}><p>Confirm deletion</p></Modal>)
    expect(screen.getByRole('dialog')).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(closed).toBe(true)
  })
})
