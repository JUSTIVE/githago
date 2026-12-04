export const meta = {
  name: 'feature',
  description: 'Design, implement, review (design, rigor with TLA+/everystate, performance), fix, then commit and push a githago change',
  whenToUse: 'Any githago feature or fix: args {request, visual?, repo?, maxRounds?, ship?}',
  phases: [
    { title: 'Design', detail: 'designer writes docs/design/<feature>.md' },
    { title: 'Implement', detail: 'implementer builds it, tests pass' },
    { title: 'Review', detail: 'design, rigor (TLA+ via everystate) and performance reviewers in parallel' },
    { title: 'Fix', detail: 'implementer fixes blockers and majors; their reviewers look again' },
    { title: 'Ship', detail: 'commit and push once no blocker or major is left' },
  ],
}

// args: a string (the request), or
//   { request, visual = true, repo, maxRounds = 2, ship = true, implModel = 'sonnet', implEffort = 'medium' }
// visual: false skips the designer and the design reviewer (logic-only work).
// repo: the repository screenshots use (default: crepe, a large one).
// implModel / implEffort: the model and effort of every implementer call
// (build, fixes, commit); the designer and reviewers inherit the session's.
const input = typeof args === 'string' ? { request: args } : (args || {})
const request = input.request
if (!request) throw new Error('feature: pass the request, e.g. {request: "Show stash diffs"}')
const visual = input.visual !== false
const repo = input.repo || '/Users/biscuit/git/cookieplace/crepe'
const maxRounds = input.maxRounds ?? 2
const ship = input.ship !== false
const IMPL_OPTS = { agentType: 'implementer', model: input.implModel || 'sonnet', effort: input.implEffort || 'medium' }

const DESIGN = {
  type: 'object',
  properties: {
    brief_path: { type: 'string' },
    summary: { type: 'string' },
    acceptance: { type: 'array', items: { type: 'string' } },
    ui_changes: { type: 'array', items: { type: 'string' } },
  },
  required: ['brief_path', 'summary', 'acceptance'],
}

const IMPL = {
  type: 'object',
  properties: {
    files: { type: 'array', items: { type: 'string' } },
    summary: { type: 'string' },
    tests_passed: { type: 'boolean' },
    test_summary: { type: 'string' },
    clippy_warnings: { type: 'number' },
    screenshots: { type: 'array', items: { type: 'string' } },
    unverified: { type: 'array', items: { type: 'string' } },
  },
  required: ['files', 'summary', 'tests_passed', 'test_summary'],
}

const FINDINGS = {
  type: 'object',
  properties: {
    findings: {
      type: 'array',
      items: {
        type: 'object',
        properties: {
          severity: { type: 'string', enum: ['blocker', 'major', 'minor'] },
          where: { type: 'string' },
          problem: { type: 'string' },
          evidence: { type: 'string' },
          fix: { type: 'string' },
        },
        required: ['severity', 'where', 'problem', 'fix'],
      },
    },
    checked: { type: 'array', items: { type: 'string' } },
  },
  required: ['findings', 'checked'],
}

const SHIPPED = {
  type: 'object',
  properties: {
    committed: { type: 'boolean' },
    commit: { type: 'string' },
    pushed: { type: 'boolean' },
    note: { type: 'string' },
  },
  required: ['committed', 'pushed'],
}

// ── Design ───────────────────────────────────────────────────────────────
let design = null
if (visual) {
  phase('Design')
  design = await agent(
    `Design this githago change and write its brief:\n\n${request}\n\n` +
      `Screenshots of the current app: scripts/shot.sh ${repo} <out.png> [scene] [light|dark].`,
    { label: 'designer', phase: 'Design', agentType: 'designer', schema: DESIGN },
  )
  if (!design) throw new Error('feature: the designer did not return a brief')
  log(`brief: ${design.brief_path}`)
}

// ── Implement ────────────────────────────────────────────────────────────
phase('Implement')
const briefNote = design
  ? `Build it from the design brief at ${design.brief_path}. Its acceptance criteria:\n- ${design.acceptance.join('\n- ')}\n`
  : 'There is no design brief: this is a change without a visible surface.\n'
// Fix rounds run only the tests near the change; the full suite runs once,
// at the first build and again just before the commit.
const FIX_TESTS_RULE =
  '\nIn this fix round run cargo build and only the tests that cover what you touched (the unit tests of the ' +
  'changed modules and the integration tests under tests/ for those areas), not the whole suite. ' +
  'Report tests_passed for those tests.'
const TESTS_RULE =
  '\nReport tests_passed true when every test passes, or when the only failing tests also fail on HEAD without the change ' +
  '(check that by running them on HEAD, e.g. in a scratch worktree); name those pre-existing failures in test_summary.'
let impl = await agent(`Implement this githago change:\n\n${request}\n\n${briefNote}${TESTS_RULE}`, {
  label: 'implementer',
  phase: 'Implement',
  ...IMPL_OPTS,
  schema: IMPL,
})
if (!impl) throw new Error('feature: the implementer did not finish')
log(`implemented: ${impl.files.length} files, tests ${impl.tests_passed ? 'pass' : 'FAIL'}`)

// ── Review ───────────────────────────────────────────────────────────────
const context = () =>
  `The change: ${request}\n` +
  (design ? `Design brief: ${design.brief_path}\n` : '') +
  `Files changed (uncommitted, see git diff): ${impl.files.join(', ')}\n` +
  `Implementer's summary: ${impl.summary}\n` +
  `Tests: ${impl.test_summary}\n`

const REVIEWERS = [
  ...(visual
    ? [{
        key: 'design',
        agentType: 'design-reviewer',
        prompt: () =>
          `${context()}\nReview what it looks like and how it behaves against the brief and the flat minimal system. ` +
          `Screenshot with scripts/shot.sh ${repo} <out.png> <scene> light|dark, both appearances.`,
      }]
    : []),
  {
    key: 'rigor',
    agentType: 'rigor-reviewer',
    prompt: () =>
      `${context()}\nReview the change for correctness. Model every ordering- or state-sensitive part in TLA+ ` +
      `under specs/ and check it with everystate, including a configuration that must fail; rerun existing specs that cover changed code.`,
  },
  {
    key: 'perf',
    agentType: 'perf-reviewer',
    prompt: () =>
      `${context()}\nReview the change for performance on a large repository (${repo}); measure, against the parent commit where it matters. ` +
      `Build with your own CARGO_TARGET_DIR (target/perf for the change, target/perf-parent for the parent) so you never wait on the others' cargo lock.`,
  },
]

// A re-review checks the findings that were open and what changed since,
// not the whole change again.
const review = (r, round, open = [], fix = null) =>
  agent(round
    ? `${context()}\nRe-review (round ${round + 1}), as the ${r.key} reviewer. Check only (1) whether each of these findings is fixed ` +
      `and (2) the code the fix changed (git diff against your last look: files ${fix ? fix.files.join(', ') : impl.files.join(', ')}), ` +
      `for new problems of your kind. Do not redo the whole review; findings you raised before and that still stand, keep.\n` +
      `Fix round summary: ${fix ? fix.summary : ''}\nOpen findings:\n` +
      open.filter((f) => f.reviewer === r.key).map((f, i) => `${i + 1}. [${f.severity}] ${f.where}: ${f.problem}`).join('\n')
    : r.prompt(), { label: `${r.key} review${round ? ` (round ${round + 1})` : ''}`, phase: round ? 'Fix' : 'Review', agentType: r.agentType, schema: FINDINGS })
    .then((res) => ({ key: r.key, ...(res || { findings: [], checked: [], failed: true }) }))

const blocking = (reports) =>
  reports.flatMap((r) => r.findings.filter((f) => f.severity !== 'minor').map((f) => ({ ...f, reviewer: r.key })))

phase('Review')
let reports = await parallel(REVIEWERS.map((r) => () => review(r, 0)))
reports = reports.filter(Boolean)
for (const r of reports) {
  if (r.failed) log(`${r.key} review did not finish`)
}
let open = blocking(reports)
log(`review: ${open.length} blocker/major, ${reports.flatMap((r) => r.findings).length - open.length} minor`)

// ── Fix ──────────────────────────────────────────────────────────────────
let round = 0
while (open.length && round < maxRounds) {
  round += 1
  phase('Fix')
  const list = open.map((f, i) => `${i + 1}. [${f.reviewer} · ${f.severity}] ${f.where}: ${f.problem}\n   fix: ${f.fix}${f.evidence ? `\n   evidence: ${f.evidence}` : ''}`).join('\n')
  const fixed = await agent(
    `Fix these review findings on the uncommitted githago change (${request}). ` +
      `Fix the cause, not the check; if you disagree with a finding, leave it and say why.${FIX_TESTS_RULE}\n\n${list}`,
    { label: `implementer fix (round ${round})`, phase: 'Fix', ...IMPL_OPTS, schema: IMPL },
  )
  if (!fixed) break
  impl = { ...fixed, files: [...new Set([...impl.files, ...fixed.files])] }
  // Only the reviewers that had blocking findings look again; the rest stand.
  const again = REVIEWERS.filter((r) => open.some((f) => f.reviewer === r.key))
  const redone = (await parallel(again.map((r) => () => review(r, round, open, fixed)))).filter(Boolean)
  reports = reports.map((r) => redone.find((n) => n.key === r.key) || r)
  open = blocking(reports)
  log(`round ${round}: ${open.length} blocker/major left`)
}

// ── Ship ─────────────────────────────────────────────────────────────────
const minor = reports.flatMap((r) => r.findings.filter((f) => f.severity === 'minor').map((f) => ({ ...f, reviewer: r.key })))
let shipped = null
if (open.length) {
  log(`not shipping: ${open.length} blocker/major findings remain after ${round} fix rounds`)
} else if (!impl.tests_passed) {
  log('not shipping: tests do not pass')
} else if (ship) {
  phase('Ship')
  shipped = await agent(
    `The githago change "${request}" passed review. Commit it and push.\n` +
      `- First run the full suite once: cargo test --no-fail-fast. If a test fails that does not also fail on HEAD ` +
      `(check it alone, and on HEAD in a scratch worktree), do not commit: report committed false and the failure in note.\n` +
      `- Stage only the change's files and any specs/ or docs/design/ files the review produced (never .omc/ or target/).\n` +
      `- Commit message: a subject under 72 characters, then a body saying what changed and why, ` +
      `and what the reviews that ran (${REVIEWERS.map((r) => r.key).join(', ')}) checked: ` +
      `TLA+ models and their results, performance numbers${visual ? ', design criteria' : ''}. Name no review that did not run. ` +
      `End with the line: Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n` +
      `- git push to the current branch's upstream; if git cannot read credentials, push with gh's helper for that one command: ` +
      `git -c credential.helper= -c credential.helper='!gh auth git-credential' push\nFiles: ${impl.files.join(', ')}`,
    { label: 'commit and push', phase: 'Ship', ...IMPL_OPTS, schema: SHIPPED },
  )
}

return {
  request,
  brief: design && design.brief_path,
  files: impl.files,
  tests: impl.test_summary,
  clippy_warnings: impl.clippy_warnings,
  rounds: round,
  open,
  minor,
  checked: Object.fromEntries(reports.map((r) => [r.key, r.checked])),
  shipped,
}
