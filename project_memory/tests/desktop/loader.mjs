const map = {
  '@hermes/plugin-sdk': new URL('./sdk-stub.mjs', import.meta.url).href,
  'react': process.env.PM_REACT_SHIM,
  'react/jsx-runtime': process.env.PM_JSX_SHIM
}
export async function resolve(spec, ctx, next) {
  return map[spec] ? { url: map[spec], shortCircuit: true } : next(spec, ctx)
}
