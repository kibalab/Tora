import { localize } from './i18n.js'

// Components receive one model and private, ephemeral state. There is no
// JavaScript source slot, global lookup, interpolation into HTML or URL loader.
export function evaluatePanel(expr, state) {
  const tokens = expr.trim().split(/\s+/)
  const stack = []
  const pop = () => {
    if (!stack.length) throw Error('Missing operand')
    return stack.pop()
  }
  if (tokens.length > 128) throw Error('Program limit exceeded')
  for (const token of tokens) {
    if (stack.length > 48) throw Error('Stack limit exceeded')
    let v
    if (['sqrt', 'sin', 'cos', 'abs', 'round', 'floor'].includes(token)) v = Math[token](pop())
    else if (token === 'pi') v = Math.PI
    else if (token === 'if') {
      const no = pop(), yes = pop()
      v = pop() ? yes : no
    } else if (['+', '-', '*', '/', '%', 'max', 'min', 'pow', '<', '>', '='].includes(token)) {
      const b = pop(), a = pop()
      v = ({ '+': () => a+b, '-': () => a-b, '*': () => a*b, '/': () => a/b, '%': () => a%b,
        max: () => Math.max(a,b), min: () => Math.min(a,b), pow: () => Math.pow(a,b),
        '<': () => +(a<b), '>': () => +(a>b), '=': () => +(a===b) })[token]()
    } else if (['boolean','number'].includes(typeof state[token])) v = Number(state[token])
    else if (/^[+-]?(?:\d+\.?\d*|\.\d+)(?:[Ee][+-]?\d+)?$/.test(token)) v = Number(token)
    else throw Error('Unknown input · ' + token.slice(0, 54))
    if (!Number.isFinite(v) || Math.abs(v)>1e15) throw Error('Result out of range')
    stack.push(v)
  }
  if (stack.length !== 1) throw Error('Expected a single result')
  return stack[0]
}

function normalized(f, v) {
  if (['number','range','integer'].includes(f.type)) {
    if (v === '' || !Number.isFinite(Number(v))) throw Error(f.label)
    return Math.max(f.min, Math.min(f.max, f.type === 'integer' ? Math.round(Number(v)) : Number(v)))
  }
  return v
}

function verified(check, state) {
  const test = rule => {
    const x = state[rule.field]
    return 'equals' in rule ? x === rule.equals
      : Number.isFinite(x) && x >= (rule.min ?? -Infinity) && x <= (rule.max ?? Infinity)
  }
  return check.all ? check.all.every(test) : check.any.some(test)
}

function paintScene(canvas, scene, state) {
  const ctx = canvas.getContext('2d')
  const accent = getComputedStyle(canvas).color
  const at = value => typeof value === 'number' ? value : evaluatePanel(value, state)
  ctx.setTransform(2,0,0,2,0,0)
  ctx.clearRect(0,0,480,240)
  ctx.lineWidth=2
  for (const item of scene.items || []) {
    const x = at(item.x), y = at(item.y)
    ctx.strokeStyle = ctx.fillStyle = item.color || accent
    ctx.beginPath()
    if (item.kind === 'line') {
      ctx.moveTo(x,y)
      ctx.lineTo(at(item.x2),at(item.y2))
      ctx.stroke()
    } else if (item.kind === 'circle') {
      ctx.arc(x,y,Math.abs(at(item.r)),0,2*Math.PI)
      ctx.fill()
    } else if (item.kind === 'rect') ctx.fillRect(x,y,at(item.w),at(item.h))
    else {
      ctx.font='14px system-ui'
      ctx.fillText(item.text || '',x,y)
    }
  }
  if (!scene.mesh) return
  const { vertices, faces, angle, color } = scene.mesh
  const alpha=Math.max(0,Math.min(1,at(scene.mesh.opacity ?? 1)))
  const wire=!!at(scene.mesh.wireframe ?? 0)
  const a = at(angle)*Math.PI/180, cos = Math.cos(a), sin = Math.sin(a)
  const pts = vertices.map(([x,y,z]) => {
    const depth=z*cos-x*sin
    return [240+68*(x*cos+z*sin),120-68*(y*.92-depth*.39),depth*.92+y*.39]
  })
  ctx.fillStyle=color || accent
  ctx.strokeStyle=color || accent
  const depth = ids => ids.reduce((sum,i)=>sum+pts[i][2],0)
  for (const face of [...faces].sort((a,b)=>depth(a)-depth(b))) {
    ctx.beginPath()
    for (const i of face) ctx.lineTo(pts[i][0],pts[i][1])
    ctx.closePath()
    ctx.globalAlpha=alpha*Math.max(.1,Math.min(.95,.48+depth(face)*.09))
    if (!wire) ctx.fill()
    ctx.globalAlpha=alpha
    ctx.stroke()
    ctx.globalAlpha=1
  }
}

function mountPanel(root, model) {
  if (model.version !== 1) throw Error('Unknown component version')
  const t = localize(model.locale)
  function diagnostic(error) {
    const message=error.message
    if (message==='Result out of range') return t('계산 범위를 벗어났습니다. 0으로 나누었는지 확인하세요.', message, '計算範囲外です。0 で割っていないか確認してください。')
    if (message==='Expected a single result' || message==='Missing operand') return t('수식에 필요한 숫자와 연산자의 개수를 확인하세요.', message, '式の数値と演算子の数を確認してください。')
    if (message==='Program limit exceeded' || message==='Stack limit exceeded') return t('수식을 더 짧게 나눠 보세요.', message, '式を短く分けてください。')
    if (message.startsWith('Unknown input · ')) return t('알 수 없는 필드나 연산자', 'Unknown input', '不明な項目または演算子')+' · '+message.split(' · ')[1]
    return message
  }
  const panel = document.getElementById('kd-tutorial')
  const state = Object.create(null), rows = new Map(), outputs = new Map()
  const initialized = new Set(), answers = []
  let tab, active
  const el = (parent, tag, text, cls) => {
    const child = document.createElement(tag)
    if (cls) child.className = cls
    if (text != null) child.textContent = text
    if (tag === 'button') child.type='button'
    parent.append(child)
    return child
  }
  const format = n => typeof n === 'number' ? String(Number(n.toFixed(5))) : String(n)
  root.replaceChildren()
  root.dataset.target=model.target
  if (model.description) el(root,'div',model.description,'tc-description')
  const tabs = new Map()
  if (model.tabs.length > 1) {
    const bar=el(root,'div',null,'tc-tabs')
    for (const name of model.tabs) {
      const button=el(bar,'button',name)
      button.onclick=()=>{tab=name; showTab()}
      tabs.set(name,button)
    }
  }
  function showTab() {
    for (const [name,b] of tabs) b.setAttribute('aria-pressed',String(name===tab))
    for (const { f,row } of rows.values()) row.hidden=!!f.tab && f.tab!==tab
  }
  const canvas=model.scene && el(root,'canvas')
  if (canvas) {
    canvas.width=960
    canvas.height=480
    canvas.setAttribute('aria-label',model.title)
    canvas.setAttribute('role','img')
  }
  const area=el(root,'div',null,'tc-fields')
  if (typeof model.height === 'number') area.style.maxHeight=model.height+'px'
  const notice=el(root,'div',null,'tc-feedback')
  notice.setAttribute('role','status')
  const result=el(root,'div',null,'tc-results')
  for (const [key,f] of Object.entries(model.fields)) {
    const row=el(area,'label',null,'tc-row')
    const label=el(row,'span',f.label)
    if (f.help) el(label,'small',f.help)
    const box=el(row,'span',null,'tc-control')
    const control=el(box,f.type==='select'?'select':'input')
    control.dataset.field=key
    control.setAttribute('aria-label',f.label)
    if (f.type==='select') for (const value of f.options) el(control,'option',value).value=value
    else if (f.type==='toggle') control.type='checkbox'
    else if (f.type==='program'||f.type==='text') {
      control.type='text'
      control.maxLength=512
      control.spellcheck=false
    } else {
      control.type=f.type==='range'?'range':'number'
      control.min=f.min
      control.max=f.max
      control.step=f.step
    }
    const readout=f.type==='range' && el(box,'output')
    if (f.unit) el(box,'small',f.unit)
    rows.set(key,{f,row,control,readout})
    let adjustment=''
    function changed(commit) {
      try {
        const raw=f.type==='toggle'?control.checked:control.value
        const value=normalized(f,raw)
        state[key]=value
        const clamped=control.type==='number' && Number(raw)!==value
        if (!commit || clamped) adjustment = clamped ? f.label+' · '+raw+' → '+format(value) : ''
        if (commit) sync(key)
        paint(adjustment,commit ? [key] : [])
      } catch (err) { notice.textContent=t('값 확인','Invalid value','入力を確認')+' · '+err.message }
    }
    control.oninput=()=>changed(false)
    control.onchange=()=>changed(true)
    if (control.type==='number') control.onblur=()=>sync(key)
    if (f.type==='program') {
      const run=el(box,'button',t('실행','Run','実行'))
      const answer=el(result,'output')
      answers.push(answer)
      run.onclick=()=>{
        try { answer.textContent=f.label+' = '+format(evaluatePanel(state[key],state));notice.textContent='' }
        catch(err){answer.textContent='';notice.textContent=diagnostic(err)}
      }
      control.addEventListener('keydown',ev=>{if(ev.key==='Enter'){ev.preventDefault();run.click()}})
    }
  }
  if (model.actions?.length) {
    const actions=el(area,'div',null,'tc-actions')
    for (const a of model.actions) {
      el(actions,'button',a.label).onclick=()=>{
        try {
          const patch=Object.entries(a.set).map(([k,v])=>[k,normalized(model.fields[k],v?.expr?evaluatePanel(v.expr,state):v)])
          for(const [k,v] of patch){state[k]=v;sync(k)}
          paint('',Object.keys(a.set))
        } catch(e){notice.textContent=diagnostic(e)}
      }
    }
  }
  for (const [key,item] of Object.entries(model.outputs||{})) {
    const row=el(result,'div')
    el(row,'span',item.label)
    outputs.set(key,el(row,'output'))
  }
  function sync(key) {
    const { f,control }=rows.get(key)
    if (f.type==='toggle') control.checked=state[key]
    else control.value=state[key]
  }
  // Edits invalidate calculated answers immediately. Show step feedback only
  // after committing a field in that step, never while typing or moving on.
  function paint(message='',edits) {
    if (edits) for (const answer of answers) answer.textContent=''
    try {
      for (const [key,item] of Object.entries(model.outputs||{})) {
        state[key]=evaluatePanel(item.expr,state)
        outputs.get(key).textContent=format(state[key])+(item.unit?' '+item.unit:'')
      }
      if (canvas) paintScene(canvas,model.scene,state)
      for (const [key,{readout}] of rows) if (readout) readout.textContent=format(state[key])
      notice.textContent=message
    } catch (e) {
      notice.textContent=diagnostic(e)
      for(const key of outputs.keys()) { delete state[key];outputs.get(key).textContent='—' }
    }
    const pending=model.steps.find(step=>!verified(step.check,state))
    const step=model.steps.find(item=>item===pending || (!initialized.has(item.id) && item.initial))
    if (step && !initialized.has(step.id)) {
      initialized.add(step.id)
      if (step.initial) {
        for(const [key,value] of Object.entries(step.initial)){
          state[key]=normalized(model.fields[key],value)
          sync(key)
        }
        return paint(message)
      }
    }
    const highlight=pending?.highlight ?? (pending?.check.all || pending?.check.any || []).map(x=>x.field)
    let nextTab
    for (const [key,field] of rows) {
      const selected=highlight.includes(key)
      if (selected && field.f.tab) nextTab ??= field.f.tab
      field.row.toggleAttribute('data-focus',selected)
    }
    if (nextTab && active!==pending) tab=nextTab
    if (pending?.feedback && active===pending && !notice.textContent &&
        edits?.some(key=>highlight.includes(key))) {
      notice.textContent=pending.feedback
    }
    active=pending
    showTab()
    if (model.steps.length) {
      const detail=model.steps.map(task=>({id:task.id,passed:verified(task.check,state)}))
      panel?.dispatchEvent(new CustomEvent('tora:component-result',{detail}))
    }
  }
  function restart() {
    initialized.clear()
    for (const answer of answers) answer.textContent=''
    active=undefined
    tab=model.tab || model.tabs[0]
    for (const [key,{f}] of rows) {state[key]=f.value;sync(key)}
    paint()
  }
  if (model.steps.length && panel?.querySelector('.kt-progress button')) {
    document.addEventListener('tora:practice-reset',restart)
  }
  restart()
}

export function initComponents() {
  for (const root of document.querySelectorAll('[data-tora-panel]')) {
    try {mountPanel(root,JSON.parse(root.dataset.toraPanel))}
    catch(err){root.setAttribute('role','alert');root.textContent=err.message}
  }
}
