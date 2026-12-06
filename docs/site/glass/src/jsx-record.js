// csp.mjs only: React's JSX runtime, recording the text of every <style href>
// a component creates, exactly as the browser will insert it. (React's server
// render merges such blocks into one, so its output cannot be hashed.)
// csp.mjs points every other import of react/jsx-runtime here; this one
// reaches the real runtime.
import * as runtime from 'react/jsx-runtime'

export const Fragment = runtime.Fragment
export const styles = new Map()
const record = (type, props) => {
  if (type === 'style' && props && props.href && typeof props.children === 'string') styles.set(props.href, props.children)
}
export function jsx(type, props, key) {
  record(type, props)
  return runtime.jsx(type, props, key)
}
export function jsxs(type, props, key) {
  record(type, props)
  return runtime.jsxs(type, props, key)
}
