import { expect, test } from 'vitest'
import { tokenFromHash } from './hub.svelte'

test('tokenFromHash', () => {
  expect(tokenFromHash('#token=abc123')).toBe('abc123')
  expect(tokenFromHash('')).toBe('')
  expect(tokenFromHash('#otro=1')).toBe('')
})
