/**
 * 三国演弈棋统一沙盒面板。主图层呈现放大棋盘与顶栏状态，三国军情与议和置于独立浮层。
 */
'use strict'

const board = $('board')
const moveList = $('move-list')
const stage = $('stage')
const councilLayer = $('council-layer')
const councilToggle = $('council-toggle')
const councilClose = $('council-close')
const councilBackdrop = $('council-backdrop')
const sizeButtons = Array.from(document.querySelectorAll('[data-size-opt]'))
const viewButtons = Array.from(document.querySelectorAll('[data-view-opt]'))

const points = new Map()
const columns = 'ABCDEFGHIJKLMNOPQ'
const centers = [42, 90, 135, 176, 228, 274, 318, 365, 412, 456, 501, 547, 593, 643, 686, 731, 778]
const kindNames = ['主帅', '车', '马', '炮', '相', '士', '兵', '汉帝']
const drawActions = new Set(['offer_draw', 'accept_draw', 'decline_draw'])
const perspectiveDeg = { wei: 0, wu: -90, shu: 180 }
const campFocus = { wu: 'A9', wei: 'I1', shu: 'I17' }
const luoyangSpots = [
  ['魏国盟点', 'Q10'],
  ['吴国盟点', 'P9'],
  ['蜀国盟点', 'Q8'],
  ['汉帝刘协', 'Q9']
]

let selected
let pieces = new Map()
const routes = new Map()
const starts = new Map()
let focusAt = 'I1'
let speed = 1
let running = []
let councilOpen = false
let viewerCamp = null
let perspective = 'wei'
let manualPerspective = null
let lastViewerKey = ''
let boardDeg = 0
let rotTimer = null

const scheduler = window.AtpSandboxMotion.createSandboxMotionScheduler({
  root: board,
  onGroup({ cues, anchors }) {
    for (const cue of cues) {
      if (cue.kind !== 'move') continue
      const start = anchors.get('instance:' + cue.from?.id)
      const end = anchors.get('instance:' + cue.to?.id)
      const cell = points.get(cue.to?.id?.replace(/^point_/, ''))
      const disc = cell?.querySelector('.disc')
      if (!start || !end || !disc?.animate) continue
      const counter = 'rotate(' + (-boardDeg) + 'deg)'
      const startTransform = counter + ' translate(' + (start.cx - end.cx) + 'px,' + (start.cy - end.cy) + 'px)'
      const endTransform = counter + ' translate(0px,0px)'
      cell.classList.add('animating')
      const animation = disc.animate([{ transform: startTransform }, { transform: endTransform }], {
        duration: 330 / speed,
        easing: 'cubic-bezier(.2,.65,.3,1)'
      })
      running.push([cell, animation])
    }
  },
  onComplete() {
    for (const [cell, animation] of running) {
      animation.cancel()
      cell.classList.remove('animating')
    }
    running = []
  }
})

function cellName(x, y) { return columns[x] + (17 - y) }

function makeBoard() {
  const nodes = document.createDocumentFragment()
  for (let y = 0; y < 17; y++) {
    for (let x = 0; x < 17; x++) {
      if ((x < 4 || x > 12) && (y < 4 || y > 12)) continue
      const at = cellName(x, y)
      const cell = document.createElement('button')
      cell.type = 'button'
      cell.className = 'point'
      cell.dataset.at = at
      cell.dataset.instanceId = 'point_' + at
      cell.style.left = centers[x] / 8.2 + '%'
      cell.style.top = centers[y] / 8.2 + '%'
      cell.setAttribute('aria-label', at)
      cell.tabIndex = at === focusAt ? 0 : -1
      points.set(at, cell)
      nodes.append(cell)
    }
  }
  $('points').append(nodes)
}

function setCouncilOpen(next) {
  councilOpen = !!next
  councilLayer.hidden = !councilOpen
  councilToggle.setAttribute('aria-expanded', String(councilOpen))
  if (councilOpen) councilClose.focus()
}

function applyPerspective(camp, animate) {
  const next = Object.prototype.hasOwnProperty.call(perspectiveDeg, camp) ? camp : 'wei'
  const nextDeg = perspectiveDeg[next]
  const changed = next !== perspective || nextDeg !== boardDeg
  perspective = next
  boardDeg = nextDeg
  if (rotTimer !== null) {
    clearTimeout(rotTimer)
    rotTimer = null
  }
  if (animate && changed) {
    scheduler.preempt()
    board.classList.add('rot-animate')
    rotTimer = setTimeout(() => {
      rotTimer = null
      board.classList.remove('rot-animate')
    }, 320)
  } else {
    board.classList.remove('rot-animate')
  }
  board.style.setProperty('--board-rot', boardDeg + 'deg')
  board.dataset.perspective = perspective
  for (const btn of viewButtons) {
    const opt = btn.dataset.viewOpt
    const isMine = viewerCamp === opt
    btn.setAttribute('aria-pressed', String(opt === perspective))
    btn.classList.toggle('mine', isMine)
    btn.title = (isMine ? '回到我方主视角（' : '切换到') + names[opt] + '国朝下' + (isMine ? '）' : '视角')
  }
  const meta = $('perspective-meta')
  if (meta) {
    if (viewerCamp) {
      meta.textContent = perspective === viewerCamp ? '我方·' + names[viewerCamp] + '位' : '手动·' + names[perspective] + '位'
    } else {
      meta.textContent = '观局·' + names[perspective] + '位'
    }
  }
}

function submitAction(type, payload) {
  scheduler.preempt()
  panel.submit(type, payload)
}

function inspect(at) {
  if (!panel.view || panel.busy) return
  panel.error = ''
  if (panel.allows('move_piece') && routes.get(selected)?.has(at)) {
    submitAction('move_piece', routes.get(selected).get(at))
    return
  }
  scheduler.preempt()
  selected = selected !== at && pieces.has(at) ? at : undefined
  renderBoard()
  renderInfo()
}

function renderBoard() {
  const destinations = routes.get(selected)
  const last = panel.view.public_state.last
  for (const [at, cell] of points) {
    const man = pieces.get(at)
    const selectedHere = selected === at
    const movable = !panel.readOnly && routes.has(at)
    cell.classList.toggle('occupied', !!man)
    cell.classList.toggle('movable', movable)
    cell.classList.toggle('selected', selectedHere)
    cell.classList.toggle('legal', !!destinations?.has(at))
    cell.classList.toggle('last-from', last?.from === at)
    cell.classList.toggle('last-to', last?.to === at)
    const asset = man ? man.owner + '_' + man.kind : ''
    if (cell.dataset.asset !== asset) {
      cell.replaceChildren()
      if (man) {
        const disc = document.createElement('span')
        disc.className = 'disc'
        sprite(disc, asset)
        cell.append(disc)
      }
      cell.dataset.asset = asset
    }
    const label = man ? names[man.owner] + '·' + man.name + '（' + kindNames[kinds.indexOf(man.kind)] + '）' : '空点'
    cell.title = at + ' ' + label
    cell.setAttribute('aria-label', cell.title + (destinations?.has(at) ? '，可落子' : ''))
    cell.setAttribute('aria-pressed', String(selectedHere))
  }
}

function hanPatron(state) {
  return state.pieces.find(p => p.home === 'han' && p.kind !== 'emperor')?.owner || null
}

function renderHud(view, state, patron) {
  const side = state.turn ? names[state.turn] : ''
  const sigilAsset = state.result ? 'han_emperor' : (state.turn ? state.turn + '_king' : 'han_emperor')
  sprite($('turn-sigil'), sigilAsset)

  $('phase').textContent = state.result ? '终局' : '第 ' + (state.ply + 1) + ' 手'
  $('turn').textContent = state.result
    ? (state.result.reason === 'agreed_draw' ? '三国和棋' : '天下归一')
    : side + (view.phase === 'draw_vote' ? '国表态' : '国行棋')

  const chip = $('diplomacy-chip')
  if (state.treaty_used) {
    const parts = []
    if (state.alliance) parts.push(state.alliance.map(c => names[c]).join('') + '盟')
    if (patron) parts.push(names[patron] + '掌汉')
    chip.textContent = parts.join(' · ') || '盟约已解'
    chip.hidden = false
  } else {
    chip.hidden = true
  }

  const seatNames = new Map(view.players.map(seat => [seat.actor_id, seat.display_name]))
  const pills = state.countries.map(c => {
    const btn = document.createElement('button')
    btn.type = 'button'
    btn.className = 'camp-pill' +
      (!c.live ? ' out' : '') +
      (c.live && state.turn === c.camp && !state.result ? ' active' : '') +
      (c.live && c.checked ? ' checked' : '')
    btn.dataset.camp = c.camp
    btn.title = '打开三国军情'
    const sigil = document.createElement('span')
    sigil.className = 'sigil disc'
    sprite(sigil, c.camp + '_king')
    const who = document.createElement('span')
    who.className = 'camp-name'
    who.textContent = seatNames.get(c.actor) || c.name
    const tail = document.createElement('span')
    tail.className = 'camp-tail'
    const count = document.createElement('span')
    count.className = 'camp-count'
    count.textContent = c.live ? c.strength + '子' : '出局'
    tail.append(count)
    if (c.live && c.checked) {
      const tag = document.createElement('span')
      tag.className = 'camp-tag'
      tag.textContent = '将'
      tail.append(tag)
    }
    btn.append(sigil, who, tail)
    btn.addEventListener('click', () => setCouncilOpen(true))
    return btn
  })
  $('hud-camps').replaceChildren(...pills)

  const needsVote = !panel.readOnly && view.allowed_actions.some(a => a.action_type === 'accept_draw' || a.action_type === 'decline_draw')
  $('council-dot').hidden = !needsVote
}

function makeActionButton(action, primary) {
  const button = document.createElement('button')
  button.type = 'button'
  button.className = 'action-btn' + (primary ? ' action-btn-primary' : '')
  button.textContent = action.label
  button.disabled = panel.busy
  button.addEventListener('click', () => submitAction(action.action_type, {}))
  return button
}

function renderCouncil(view, state, patron) {
  const phaseText = state.result ? '终局复盘' : view.phase === 'draw_vote' ? '议和表态中' : '第 ' + (state.ply + 1) + ' 手 · 对弈中'
  $('council-phase').textContent = phaseText

  const aliveCount = state.countries.filter(c => c.live).length
  $('alive-count').textContent = '存 ' + aliveCount + ' 国'

  const seatNames = new Map(view.players.map(seat => [seat.actor_id, seat.display_name]))
  const rows = state.countries.map(c => {
    const row = document.createElement('div')
    row.className = 'country' + (!c.live ? ' out' : '') + (c.live && state.turn === c.camp && !state.result ? ' active' : '')
    row.dataset.camp = c.camp

    const sigil = document.createElement('span')
    sigil.className = 'sigil disc'
    sprite(sigil, c.camp + '_king')

    const info = document.createElement('div')
    info.className = 'country-info'
    const who = document.createElement('span')
    who.className = 'who'
    who.textContent = names[c.camp] + ' · ' + (seatNames.get(c.actor) || c.name)
    info.append(who)

    const badges = document.createElement('div')
    badges.className = 'country-badges'
    if (viewerCamp === c.camp) {
      const b = document.createElement('span')
      b.className = 'badge badge-me'
      b.textContent = '我方'
      badges.append(b)
    }
    if (c.live && state.turn === c.camp && !state.result) {
      const b = document.createElement('span')
      b.className = 'badge badge-turn'
      b.textContent = view.phase === 'draw_vote' ? '表态中' : '行棋中'
      badges.append(b)
    }
    if (c.live && c.checked) {
      const b = document.createElement('span')
      b.className = 'badge badge-check'
      b.textContent = '被将军'
      badges.append(b)
    }
    if (state.alliance?.includes(c.camp)) {
      const b = document.createElement('span')
      b.className = 'badge badge-ally'
      b.textContent = '结盟中'
      badges.append(b)
    }
    if (patron === c.camp) {
      const b = document.createElement('span')
      b.className = 'badge badge-han'
      b.textContent = '掌汉军'
      badges.append(b)
    }
    if (badges.childElementCount > 0) info.append(badges)

    const strength = document.createElement('span')
    strength.className = 'strength'
    strength.textContent = !c.live ? '出局' : c.strength + ' 子'

    row.append(sigil, info, strength)
    return row
  })
  $('countries').replaceChildren(...rows)

  if (!state.treaty_used) {
    $('han-badge').textContent = '未触发'
    $('treaty').textContent = '汉军尚未出动。三国俱在时，本国马抵异国盟点即结盟并由第三方掌汉军；入 Q9 可废帝独掌汉军。'
    const chips = luoyangSpots.map(([title, coord]) => {
      const item = document.createElement('div')
      item.className = 'coord-chip'
      const label = document.createElement('span')
      label.textContent = title
      const code = document.createElement('strong')
      code.textContent = coord
      item.append(label, code)
      return item
    })
    $('luoyang-points').replaceChildren(...chips)
  } else {
    $('han-badge').textContent = patron ? names[patron] + '军节制' : '已离盘'
    $('treaty').textContent =
      (state.alliance ? state.alliance.map(c => names[c]).join('、') + '两国结盟，盟友不可互吃。' : '当前已无盟约。') +
      (patron ? '洛阳汉军三车一炮现归' + names[patron] + '国调遣。' : '汉军已全部离盘。')
    $('luoyang-points').replaceChildren()
  }

  $('last-move').textContent = state.last ? state.last.name + ' ' + state.last.from + ' → ' + state.last.to : '尚未落子'
  $('summary').textContent = state.summary

  const allowedDraw = panel.readOnly ? [] : view.allowed_actions.filter(a => drawActions.has(a.action_type))
  const actionButtons = allowedDraw.map((a, idx) => makeActionButton(a, a.action_type === 'accept_draw' || (idx === 0 && allowedDraw.length === 1)))
  $('actions').replaceChildren(...actionButtons)

  const quickButtons = panel.readOnly
    ? []
    : allowedDraw
        .filter(a => a.action_type === 'accept_draw' || a.action_type === 'decline_draw')
        .map(a => makeActionButton(a, a.action_type === 'accept_draw'))
  $('quick-actions').replaceChildren(...quickButtons)

  let hint = ''
  if (allowedDraw.length === 0) {
    if (state.result) hint = '本局已结束。'
    else if (panel.readOnly) hint = '当前为只读观局视角。'
    else if (view.phase === 'draw_vote') hint = '已表态，等待其余存活方回应。'
    else hint = '轮到本方行棋时可在此提议和棋。'
  }
  $('actions-hint').textContent = hint
}

function boardNotice(state) {
  if (panel.error) return panel.error
  if (panel.busy) return '行动处理中…'
  if (state.result) return state.result.summary
  const man = pieces.get(selected)
  if (man) {
    const count = routes.get(selected)?.size || 0
    return man.name + ' · ' + kindNames[kinds.indexOf(man.kind)] + ' · ' + selected +
      (count ? ' — 可选 ' + count + ' 个落点。' : ' — 当前无可用落点。')
  }
  if (panel.allows('move_piece')) return '点选棋子和落点，或从棋谱选招，再在底部确认。'
  if (panel.view.phase === 'draw_vote') {
    if (panel.allows('accept_draw')) return names[state.draw_proposer] + '国提议和棋，请选择同意或继续对弈。'
    return names[state.draw_proposer] + '国提出议和，等待表态。'
  }
  return panel.readOnly ? '观局中 · 可点击棋子查看将领姓名。' : '等待对方落子 · 可点击棋子查看将领信息。'
}

function renderInfo() {
  if (!panel.view) return
  const view = panel.view
  const state = view.public_state
  const patron = hanPatron(state)
  renderHud(view, state, patron)
  renderCouncil(view, state, patron)
  $('notice').textContent = boardNotice(state)
  moveList.hidden = !starts.size || !!panel.error
  moveList.disabled = panel.busy
  $('feedback').textContent = panel.error || (panel.busy ? '行动处理中…' : '')
}

function setFocus(at) {
  if (!points.has(at)) return
  points.get(focusAt).tabIndex = -1
  focusAt = at
  points.get(at).tabIndex = 0
}

moveList.addEventListener('change', () => {
  const notation = moveList.value
  moveList.value = ''
  if (starts.has(notation)) submitAction('move_piece', notation)
})

board.addEventListener('click', event => {
  const cell = event.target.closest('.point')
  if (cell) {
    setFocus(cell.dataset.at)
    inspect(cell.dataset.at)
  }
})

function screenOffsetToBoard(sx, sy) {
  if (boardDeg === -90) return [-sy, sx]
  if (boardDeg === 180) return [-sx, -sy]
  if (boardDeg === 90) return [sy, -sx]
  return [sx, sy]
}

board.addEventListener('keydown', event => {
  const offset = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key]
  if (!offset) return
  event.preventDefault()
  const [bx, by] = screenOffsetToBoard(offset[0], offset[1])
  const at = cellName(columns.indexOf(focusAt[0]) + bx, 17 - Number(focusAt.slice(1)) + by)
  if (points.has(at)) {
    setFocus(at)
    points.get(at).focus()
  }
})

councilToggle.addEventListener('click', () => setCouncilOpen(!councilOpen))
councilClose.addEventListener('click', () => {
  setCouncilOpen(false)
  councilToggle.focus()
})
councilBackdrop.addEventListener('click', () => {
  setCouncilOpen(false)
  councilToggle.focus()
})

for (const btn of viewButtons) {
  btn.addEventListener('click', () => {
    const next = btn.dataset.viewOpt
    manualPerspective = viewerCamp && next === viewerCamp ? null : next
    applyPerspective(next, true)
  })
}

for (const btn of sizeButtons) {
  btn.addEventListener('click', () => {
    const nextSize = btn.dataset.sizeOpt
    stage.dataset.size = nextSize
    for (const item of sizeButtons) {
      item.setAttribute('aria-pressed', String(item.dataset.sizeOpt === nextSize))
    }
    requestAnimationFrame(() => panel.resize())
  })
}

window.addEventListener('keydown', event => {
  if (event.key === 'Escape') {
    if (councilOpen) {
      setCouncilOpen(false)
      councilToggle.focus()
    } else if (selected) {
      selected = undefined
      renderBoard()
      renderInfo()
    }
  }
})

function syncBoard(data, changed, reset) {
  if (reset) scheduler.resetHistory()
  if (changed) scheduler.preempt()
  const view = panel.view
  const state = view.public_state
  const mySeat = state.countries.find(c => c.actor === view.viewer_id)
  viewerCamp = mySeat ? mySeat.camp : null
  const viewerKey = (view.room_id || '') + '|' + (view.viewer_id || '')
  if (viewerKey !== lastViewerKey) {
    lastViewerKey = viewerKey
    manualPerspective = null
    setFocus(campFocus[viewerCamp || 'wei'])
  }
  applyPerspective(manualPerspective || viewerCamp || 'wei', false)
  const nextPieces = new Map(state.pieces.map(p => [p.at, p]))
  if (reset || pieces.get(selected)?.id !== nextPieces.get(selected)?.id) selected = undefined
  pieces = nextPieces
  routes.clear()
  starts.clear()
  const move = view.allowed_actions.find(a => a.action_type === 'move_piece')
  if (!panel.readOnly && move) {
    for (const { const: notation, 'x-route': route } of move.payload_schema.oneOf) {
      const [from, to] = route.split('-')
      if (!routes.has(from)) routes.set(from, new Map())
      routes.get(from).set(to, notation)
      starts.set(notation, from)
    }
  }
  moveList.replaceChildren(new Option('按棋谱选招', ''), ...Array.from(starts.keys(), text => new Option(text, text)))
  renderBoard()
  renderInfo()
  speed = Number.isFinite(data.speed) && data.speed > 0 ? data.speed : 1
  scheduler.schedule(data.presentation || null, speed)
}

makeBoard()
const panel = connectPanel('board', syncBoard, state => {
  if (state.action_type === 'move_piece' && starts.has(state.payload)) {
    selected = starts.get(state.payload)
    panel.error = state.payload
  } else if (state.action_type === 'move_piece' && state.draft_id && !state.busy) {
    panel.error = '请先取消底部空白草稿，再从棋盘或棋谱选招。'
  } else if (!state.action_type) selected = undefined
  renderBoard()
  renderInfo()
})
