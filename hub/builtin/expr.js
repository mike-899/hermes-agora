// Utilidades compartidas por graficador y diagramador (se inyectan donde la plantilla lo pide).
// hxExpr(texto) → función (env) => número. Parser propio, sin eval: + - * / % ^, paréntesis, 2x (producto implícito),
// constantes pi/e/tau, funciones sin cos tan asin acos atan atan2 sinh cosh tanh sqrt abs exp ln log floor ceil round
// min max pow sign. Las variables salen de `env` (x, y, t y los controles).
const hxExpr = (() => {
  const F = { sin: Math.sin, cos: Math.cos, tan: Math.tan, asin: Math.asin, acos: Math.acos, atan: Math.atan, atan2: Math.atan2,
    sinh: Math.sinh, cosh: Math.cosh, tanh: Math.tanh, sqrt: Math.sqrt, abs: Math.abs, exp: Math.exp, ln: Math.log, log: Math.log10,
    floor: Math.floor, ceil: Math.ceil, round: Math.round, min: Math.min, max: Math.max, pow: Math.pow, sign: Math.sign };
  const K = { pi: Math.PI, e: Math.E, tau: 2 * Math.PI };
  const cache = new Map();
  return function compile(src) {
    src = String(src).trim();
    if (cache.has(src)) return cache.get(src);
    const re = /\s*(\d*\.?\d+(?:e[+-]?\d+)?|[A-Za-z_]\w*|[-+*\/^%(),])/y;
    const tk = [];
    let m;
    while (re.lastIndex < src.length && (m = re.exec(src))) tk.push(m[1]);
    if (!tk.length || tk.join('').length < src.replace(/\s+/g, '').length) throw new Error('fórmula inválida: ' + src);
    let i = 0;
    const peek = () => tk[i];
    const isNum = (t) => /^[\d.]/.test(t);
    const isId = (t) => /^[A-Za-z_]/.test(t);
    const bad = () => new Error('fórmula inválida: ' + src);
    function sum() {
      let a = prod();
      while (peek() === '+' || peek() === '-') {
        const op = tk[i++], b = prod(), l = a;
        a = op === '+' ? (e) => l(e) + b(e) : (e) => l(e) - b(e);
      }
      return a;
    }
    function prod() {
      let a = unary();
      for (;;) {
        const t = peek();
        if (t === '*' || t === '/' || t === '%') {
          i++;
          const b = unary(), l = a;
          a = t === '*' ? (e) => l(e) * b(e) : t === '/' ? (e) => l(e) / b(e) : (e) => l(e) % b(e);
        } else if (t && (isId(t) || isNum(t) || t === '(')) {
          const b = unary(), l = a; // 2x, 3(x+1)
          a = (e) => l(e) * b(e);
        } else return a;
      }
    }
    function unary() {
      if (peek() === '-') { i++; const a = unary(); return (e) => -a(e); }
      if (peek() === '+') { i++; return unary(); }
      const a = atom();
      if (peek() === '^') { i++; const b = unary(); return (e) => Math.pow(a(e), b(e)); }
      return a;
    }
    function atom() {
      const t = tk[i++];
      if (t === undefined) throw bad();
      if (isNum(t)) { const v = +t; return () => v; }
      if (t === '(') { const a = sum(); if (tk[i++] !== ')') throw bad(); return a; }
      if (!isId(t)) throw bad();
      if (peek() === '(') {
        const f = Object.hasOwn(F, t) ? F[t] : null;
        if (!f) throw new Error('función desconocida: ' + t);
        i++;
        const args = [];
        if (peek() === ')') i++;
        else for (;;) {
          args.push(sum());
          const s = tk[i++];
          if (s === ')') break;
          if (s !== ',') throw bad();
        }
        return (e) => f(...args.map((a) => a(e)));
      }
      return (e) => (typeof e[t] === 'number' ? e[t] : Object.hasOwn(K, t) ? K[t] : NaN); // env puede heredar (Object.create)
    }
    const f = sum();
    if (i < tk.length) throw bad();
    cache.set(src, f);
    return f;
  };
})();

// hxControls(contenedor, controles, env, onChange): sliders {type:"slider", name, min, max, step, value, label} y
// checkboxes {type:"checkbox", name, label, value}. Cada uno escribe env[name] (el checkbox vale 1 o 0).
function hxControls(box, controls, env, onChange) {
  for (const c of controls || []) {
    const name = String(c.name || '');
    if (!/^[A-Za-z_]\w*$/.test(name)) continue;
    const lab = document.createElement('label');
    const inp = document.createElement('input');
    const txt = document.createElement('span');
    txt.textContent = c.label || name;
    if (c.type === 'checkbox') {
      inp.type = 'checkbox';
      inp.checked = !!c.value;
      env[name] = inp.checked ? 1 : 0;
      inp.addEventListener('input', () => { env[name] = inp.checked ? 1 : 0; onChange(); });
      lab.append(inp, txt);
    } else {
      const min = +(c.min ?? 0), max = +(c.max ?? 10);
      inp.type = 'range';
      inp.min = min; inp.max = max; inp.step = c.step ?? (max - min) / 100;
      inp.value = env[name] = +(c.value ?? min);
      const out = document.createElement('output');
      out.textContent = +(+inp.value).toFixed(3);
      inp.addEventListener('input', () => { env[name] = +inp.value; out.textContent = +(+inp.value).toFixed(3); onChange(); });
      lab.append(txt, inp, out);
    }
    box.append(lab);
  }
}
