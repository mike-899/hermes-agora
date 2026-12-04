// Igual que Desktop (apps/desktop/src/sdk/runtime.ts): 'react' es un shim que reexporta el singleton
// por nombre. Se genera al vuelo porque el lexer de Node no ve los nombres del build de desarrollo.
import { createRequire, register } from 'node:module'
import { writeFileSync, mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const dir = process.env.REACT_DIR
const req = createRequire(`${dir}/`)
const out = mkdtempSync(join(tmpdir(), 'pm-react-'))
for (const [spec, file] of [['react', 'react.mjs'], ['react/jsx-runtime', 'jsx.mjs']]) {
  const names = Object.keys(req(spec)).filter(n => /^[A-Za-z_$][\w$]*$/.test(n) && n !== 'default')
  writeFileSync(join(out, file),
    `import { createRequire } from 'node:module'\nconst m = createRequire(${JSON.stringify(`${dir}/`)})(${JSON.stringify(spec)})\n` +
    `export default m\nexport const { ${names.join(', ')} } = m\n`)
}
process.env.PM_REACT_SHIM = pathToFileURL(join(out, 'react.mjs')).href
process.env.PM_JSX_SHIM = pathToFileURL(join(out, 'jsx.mjs')).href
register('./loader.mjs', import.meta.url)
