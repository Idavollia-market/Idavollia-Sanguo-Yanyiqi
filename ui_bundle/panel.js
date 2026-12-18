/**
 * 三国演弈棋的沙盒棋盘。依据席位投影绘制棋子，落点只取宿主给出的合法着法。
 */
'use strict'
const board = $('board')
const points = new Map()
const columns = 'ABCDEFGHIJKLMNOPQ'
const centers = [42,90,135,176,228,274,318,365,412,456,501,547,593,643,686,731,778]
const kindNames = ['主帅','车','马','炮','相','士','兵','汉帝']
let selected
let pieces = new Map(), routes = new Map(), focusAt = 'A9', speed = 1
let running = []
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
      const offset = 'translate(' + (start.cx - end.cx) + 'px,' + (start.cy - end.cy) + 'px)'
      cell.classList.add('animating')
      const animation = disc.animate([{ transform: offset }, { transform: 'none' }], {
        duration: 330 / speed, easing: 'cubic-bezier(.2,.65,.3,1)'
      })
      running.push([cell, animation])
    }
  },
  onComplete() {
    for (const [cell, animation] of running) { animation.cancel(); cell.classList.remove('animating') }
    running = []
  }
})

function cellName(x, y) { return columns[x] + (17 - y) }
function makeBoard() {
  const nodes = document.createDocumentFragment()
  for (let y = 0; y < 17; y++) for (let x = 0; x < 17; x++) {
    if ((x < 4 || x > 12) && (y < 4 || y > 12)) continue
    const at = cellName(x, y), cell = document.createElement('button')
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
  $('points').append(nodes)
}
function inspect(at) {
  if (!panel.view || panel.busy) return
  panel.error = ''
  const route = selected + '-' + at
  if (panel.allows('move_piece') && routes.get(selected)?.includes(route)) {
    scheduler.preempt()
    panel.submit('move_piece', { route })
    return
  }
  scheduler.preempt()
  selected = selected !== at && pieces.has(at) ? at : undefined
  renderBoard()
  renderInfo()
}
function renderBoard() {
  const destinations = new Set((routes.get(selected) || []).map(r => r.split('-')[1]))
  const last = panel.view.public_state.last
  for (const [at, cell] of points) {
    const man = pieces.get(at), selectedHere = selected === at
    cell.classList.toggle('occupied', !!man)
    cell.classList.toggle('selected', selectedHere)
    cell.classList.toggle('legal', destinations.has(at))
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
    cell.setAttribute('aria-label', cell.title + (destinations.has(at) ? '，可落子' : ''))
    cell.setAttribute('aria-pressed', String(selectedHere))
  }
}
function renderInfo() {
  const view = panel.view, state = view.public_state, side = names[state.turn]
  $('phase').textContent = state.result ? '终局' : '第 ' + (state.ply + 1) + ' 手'
  $('turn').textContent = state.result ? (state.result.reason === 'agreed_draw' ? '和棋' : '天下归一')
    : side + (view.phase === 'draw_vote' ? '国表态' : '国行棋')
  $('notice').textContent = boardNotice(state)
}
function boardNotice(state) {
  if (panel.error) return panel.error
  if (panel.busy) return '已提交，等待棋局更新。'
  if (state.result) return state.result.summary
  const man = pieces.get(selected)
  if (man) {
    const count = routes.get(selected)?.length || 0
    return man.name + ' · ' + kindNames[kinds.indexOf(man.kind)] + ' · ' + selected +
      (count ? '，可选 ' + count + ' 个落点。' : '')
  }
  if (panel.allows('move_piece')) return '选一枚己方棋子，再点标出的落点。'
  if (panel.view.phase === 'draw_vote') return names[state.draw_proposer] + '国提出议和。'
  return panel.readOnly ? '观局中 · 可点棋子查看姓名。' : '等待对方落子。'
}
function setFocus(at) {
  if (!points.has(at)) return
  points.get(focusAt).tabIndex = -1
  focusAt = at
  points.get(at).tabIndex = 0
}
board.addEventListener('click', event => {
  const cell = event.target.closest('.point')
  if (cell) { setFocus(cell.dataset.at); inspect(cell.dataset.at) }
})
board.addEventListener('keydown', event => {
  const offset = { ArrowLeft: [-1,0], ArrowRight: [1,0], ArrowUp: [0,-1], ArrowDown: [0,1] }[event.key]
  if (!offset) return
  event.preventDefault()
  const at = cellName(columns.indexOf(focusAt[0]) + offset[0], 17 - Number(focusAt.slice(1)) + offset[1])
  if (points.has(at)) { setFocus(at); points.get(at).focus() }
})
function syncBoard(data, changed, reset) {
  if (reset) scheduler.resetHistory()
  if (changed) scheduler.preempt()
  const view = panel.view
  const nextPieces = new Map(view.public_state.pieces.map(p => [p.at, p]))
  // 议和和收起军情都不会移动棋子；换席、回退或原位换子时才清除查看中的棋子。
  if (reset || pieces.get(selected)?.id !== nextPieces.get(selected)?.id) selected = undefined
  pieces = nextPieces
  routes = new Map()
  const move = view.allowed_actions.find(a => a.action_type === 'move_piece')
  if (!panel.readOnly && move) {
    for (const route of move.payload_schema.properties.route.enum) {
      const from = route.split('-')[0]
      if (!routes.has(from)) routes.set(from, [])
      routes.get(from).push(route)
    }
  }
  renderBoard()
  renderInfo()
  speed = Number.isFinite(data.speed) && data.speed > 0 ? data.speed : 1
  scheduler.schedule(data.presentation || null, speed)
}

makeBoard()
const panel = connectPanel('board', syncBoard, renderInfo)
