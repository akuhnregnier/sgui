// Generated graphs 05-10 (seeded, deterministic).
const { rng, sha, title, kebab, snake, pad, G, grp, beh, con } = require('./lib');
const { AREAS, TPL } = require('./vocab');

const pick = (r, a) => a[Math.floor(r() * a.length)];
const cnt = (r, x) => Math.floor(x) + (r() < x % 1 ? 1 : 0);
const FM = (s, n) => s.replace(/\{N\}/g, title(n)).replace(/\{n\}/g, n);

// Adds `count` behaviors to feature `fid`. prev = behavior-id arrays of earlier features (for cross deps).
// Returns [{id, noun}]. Roots (create behaviors) are the first behaviors per noun; others depend on their noun root.
function addBehaviors(g, r, fid, area, count, fi, prev, o = {}) {
  const w = count > 99 ? 3 : 2, nn = area.nouns.length, out = [];
  for (let s = 0; s < count; s++) {
    const noun = area.nouns[s % nn], round = Math.floor(s / nn);
    const ti = round === 0 ? 0 : ((round - 1 + fi * 5) % (TPL.length - 1)) + 1;
    const id = `${fid}-${pad(s + 1, w)}`;
    const [t, e] = TPL[ti];
    g.add(beh(id, FM(t, noun), FM(e, noun)));
    g.link(fid, 'contains', id);
    if (round > 0) g.link(id, 'depends_on', out[s % nn].id);
    if (s > 0 && r() < (o.chain ?? 0.25)) g.link(id, 'depends_on', out[s - 1].id);
    if (fi > 0) for (let k = cnt(r, o.cross ?? 0.2); k > 0; k--) {
      const f = prev[fi - 1 - Math.floor(r() * r() * fi)];
      if (f?.length) g.link(id, 'depends_on', pick(r, f).id);
    }
    out.push({ id, noun });
  }
  return out;
}

// ---------- policy / decision pools ----------
const POLS = [
  ['ACCESS-01', 'WCAG 2.2 AA Conformance', 'hard', 'All user interfaces conform to WCAG 2.2 level AA.', 'npx axe-core-cli http://localhost:3000'],
  ['PRIV-01', 'Personal Data Minimisation', 'hard', 'Only personal data required for a documented purpose is collected and stored.', 'npm run test:privacy'],
  ['PERF-01', 'API Latency Objective', 'soft', 'The 95th percentile latency of every public endpoint stays below 400 ms.', 'npm run test:latency'],
  ['SEC-02', 'Dependency Vulnerability Gate', 'hard', 'Builds fail when a dependency has a known critical vulnerability.', 'npm audit --audit-level=critical'],
  ['LOG-01', 'Structured Logging', 'soft', 'All log lines are JSON objects with level, timestamp and trace id.', 'npm run test:logs'],
  ['I18N-01', 'No Hard-Coded Strings', 'soft', 'User-visible text is read from translation catalogs, never inlined.', 'npm run lint:i18n'],
  ['RET-01', 'Data Retention Limits', 'hard', 'Personal data is deleted or anonymised within 30 days of account closure.', 'npm run test:retention'],
  ['ERR-01', 'Uniform Error Format', 'soft', 'All API errors use the problem+json media type with a stable code field.', 'npm run test:errors'],
  ['TEST-01', 'Coverage Floor', 'soft', 'Line coverage of each module stays at or above 80 percent.', 'npm run coverage -- --check'],
  ['SEC-03', 'No Secrets In Repository', 'hard', 'Secrets are never committed; scanners run on every push.', 'gitleaks detect --no-banner'],
  ['AVAIL-01', 'Availability Target', 'soft', 'Monthly availability of customer-facing services is at least 99.9 percent.', 'npm run test:slo'],
  ['MOB-01', 'Touch Target Size', 'soft', 'Interactive elements are at least 44 by 44 CSS pixels on touch devices.', 'npm run test:touch'],
  ['DOC-01', 'Public API Documented', 'soft', 'Every public endpoint appears in the OpenAPI document with examples.', 'npm run docs:check'],
  ['AUDIT-01', 'Security Event Auditing', 'hard', 'Logins, permission changes and exports are written to the audit log.', 'npm run test:audit'],
  ['BKP-01', 'Backups Verified', 'hard', 'Backups are restored into a scratch environment nightly and checked.', 'make verify-backup'],
  ['COST-01', 'Cost Tagging', 'soft', 'Every cloud resource carries tenant and service cost tags.', 'make check-tags'],
  ['LIC-01', 'Approved Licences Only', 'hard', 'Dependencies use licences from the approved allowlist.', 'npm run licence-check'],
  ['MAIL-01', 'Transactional Mail Limits', 'soft', 'No user receives more than 10 transactional emails per hour.', 'npm run test:mail'],
  ['RATE-01', 'Public Rate Limits', 'hard', 'Anonymous clients are limited to 60 requests per minute per IP.', 'npm run test:ratelimit'],
  ['CSP-01', 'Content Security Policy', 'hard', 'Pages ship a strict CSP without unsafe-inline scripts.', 'npm run test:csp'],
];
const DECS = {
  architecture: [(a) => [`${a} Is A Module`, `The ${a} capability is a module with a public interface; no other module reads its tables directly.`, 'Explicit boundaries keep the monolith splittable later.'], (a) => [`${a} Runs As A Service`, `The ${a} capability is deployed as its own service with a dedicated database schema.`, 'The owning team releases on its own cadence.']],
  stack: [(a) => [`${a} Persistence On PostgreSQL`, `${a} data is stored in PostgreSQL accessed through a typed query layer.`, 'PostgreSQL is already operated by the team.'], (a) => [`${a} Cache In Redis`, `${a} read paths use Redis with explicit TTLs and invalidation on write.`, 'Read traffic is two orders of magnitude above writes.']],
  pattern: [(a) => [`${a} Emits Domain Events`, `${a} state changes are published as immutable domain events via a transactional outbox.`, 'Other capabilities react without coupling to internals.'], (a) => [`${a} Uses Optimistic Concurrency`, `${a} updates carry a version number; stale writes are rejected with 409.`, 'Users edit concurrently and silent overwrites are unacceptable.']],
  interface: [(a) => [`${a} REST Interface`, `${a} exposes REST and JSON endpoints under a versioned path prefix.`, 'Clients already speak REST.'], (a) => [`${a} Cursor Pagination`, `${a} list endpoints use opaque cursors instead of page numbers.`, 'Offsets become slow and unstable on large, changing collections.']],
};
const CATS = ['stack', 'pattern', 'architecture', 'interface'];
const SRC = ['REQ', 'SPEC', 'RFC'];

// contract factories for area/noun
const mkDom = (id, a, n) => con('domain', id, title(n), `A ${n} belongs to exactly one tenant, has a stable identifier and a lifecycle managed by the ${a.name} capability.`, { constraints: [`A ${n} is never shared across tenants`], verification: [`npm test -- --grep ${id}`] });
const mkDm = (id, a, n) => con('data_model', id, `${title(n)} Table`, `The ${n} entity is stored in table \`${snake(n)}s\` with a uuid primary key, tenant_id, created_at and updated_at.`, { constraints: ['All foreign keys are indexed', 'Deletes are soft deletes via deleted_at'], verification: [`psql -c "\\d ${snake(n)}s"`] });
const mkApi = (id, a, n) => con('api_contract', id, `${title(n)} API`, `GET /api/v1/${kebab(n)}s lists, POST creates, and GET/PATCH/DELETE /api/v1/${kebab(n)}s/{id} read, update and delete ${n} resources.`, { constraints: ['List responses are cursor paginated', 'Unknown ids return 404'], verification: [{ kind: 'http', method: 'GET', url: `http://localhost:3000/api/v1/${kebab(n)}s`, expectStatus: 200 }] });
const mkUi = (id, a, n) => con('ui_contract', id, `${a.name} ${title(n)} List`, `The ${n} list renders loading, empty, error and populated states, with keyboard-reachable row actions.`, { constraints: ['Empty state offers a primary create action'], verification: [{ kind: 'observation', description: `The ${n} list shows all four states in Storybook` }] });

// ---------- generic product (08, 09, 10) ----------
function product({ seed, total, features, cross, chain = 0.25, rich, extraImpl = 0, nPol, dir, name, descr }) {
  const r = rng(seed), g = new G();
  const QP = [['', ''], ['ADM-', 'Admin '], ['MOB-', 'Mobile '], ['PTR-', 'Partner '], ['ENT-', 'Enterprise '], ['LAB-', 'Labs ']];
  // layers + shared governance (small closures keep graph_check fast)
  for (const [id, t, d] of [['PLATFORM', 'Core Platform', 'Runtime, gateway and security baseline.'], ['DATA', 'Data Layer', 'Persistence and storage conventions.'], ['UI-KIT', 'UI Kit', 'Shared visual language and components.'], ['OPS', 'Delivery And Operations', 'Build, release and verification machinery.']]) g.add(grp('layer', id, t, d));
  const sd = (id, t, cat, st, why) => g.add(con('decision', id, t, st, { category: cat, rationale: why }));
  sd('DEC-PLAT-01', 'Modular Monolith Core', 'architecture', 'The backend ships as one deployable with one module per capability.', 'Operational simplicity outweighs independent scaling at the current size.');
  sd('DEC-PLAT-02', 'Transactional Outbox Events', 'pattern', 'State changes publish domain events through a transactional outbox.', 'Avoids lost events between database and broker.');
  sd('DEC-DATA-01', 'PostgreSQL As System Of Record', 'stack', 'PostgreSQL is the system of record for all transactional data.', 'Mature tooling and strong consistency.');
  sd('DEC-UI-01', 'Token-Driven Components', 'interface', 'Components consume design tokens as CSS custom properties and never hard-code colours.', 'Theming and dark mode become configuration.');
  g.link('PLATFORM', 'contains', 'DEC-PLAT-01', 'DEC-PLAT-02'); g.link('DATA', 'contains', 'DEC-DATA-01'); g.link('UI-KIT', 'contains', 'DEC-UI-01');
  for (const [id, t, st, v, d, l] of [['FND-REPO-01', 'Repository Scaffolding', 'The repository has src/, tests/ and package.json with lint, test and build scripts.', ['test -d src', 'test -d tests', 'grep -q \'"build"\' package.json'], ['DEC-PLAT-01'], 'PLATFORM'], ['FND-DB-01', 'Migration Tooling', 'migrations/ holds ordered SQL files applied by `npm run migrate`.', ['test -d migrations'], ['DEC-DATA-01'], 'DATA'], ['FND-CI-01', 'CI Workflow', 'A CI workflow file runs lint, test and build on every push.', ['test -f .github/workflows/ci.yml'], ['DEC-PLAT-01'], 'OPS']]) {
    g.add(con('foundation', id, t, st, { verification: v, rationale: 'Agents need stable scaffolding to anchor generated code.' })); g.link(id, 'depends_on', ...d); g.link(l, 'contains', id); g.link(l, 'depends_on', id);
  }
  g.link('UI-KIT', 'depends_on', 'PLATFORM'); g.link('DATA', 'depends_on', 'PLATFORM'); g.link('OPS', 'depends_on', 'PLATFORM');
  for (const d of ['DEC-PLAT-01', 'DEC-PLAT-02']) g.link(d, 'constrains', 'PLATFORM'); g.link('DEC-DATA-01', 'constrains', 'DATA'); g.link('DEC-UI-01', 'constrains', 'UI-KIT');
  g.add(con('artifact', 'ART-TOKENS-01', 'Design Token Export (Pinned)', 'Pinned export of the design token source.', { artifact: { sha256: sha('ART-TOKENS-01'), source: 'figma://file/tokens', format: 'tokens-studio-json' }, verification: ['specgraph verify-artifacts --id ART-TOKENS-01'] }));
  g.link('UI-KIT', 'contains', 'ART-TOKENS-01');
  ['Colour Palette', 'Typography Scale', 'Spacing Scale', 'Radius And Elevation', 'Motion Timing', 'Breakpoints'].forEach((t, i) => {
    const id = `DT-GLOBAL-${pad(i + 1)}`;
    g.add(con('design_token', id, t, `The ${t.toLowerCase()} is defined once in the token source and consumed as CSS custom properties.`, { constraints: ['No component hard-codes values covered by this token'], verification: [{ kind: 'observation', description: `CSS audit finds no literals duplicating ${t.toLowerCase()}` }], pins: [{ id: 'ART-TOKENS-01', sha256: sha('ART-TOKENS-01') }] }));
    g.link(id, 'derived_from', 'ART-TOKENS-01'); g.link('UI-KIT', 'contains', id);
  });
  const pipes = ['LINT', 'UNIT', 'BUILD', 'E2E', 'STAGING', 'PROD'].map((s, i, a) => {
    const id = `PIPE-${s}-01`;
    g.add(con('pipeline', id, `${title(s.toLowerCase())} Stage`, `The ${s.toLowerCase()} stage runs on every merge and must pass before the next stage starts.`, { verification: [`make ${s.toLowerCase()}`] }));
    g.link('OPS', 'contains', id); if (i) g.link(id, 'depends_on', `PIPE-${a[i - 1]}-01`); return id;
  });
  g.add(con('equivalence_contract', 'EQ-SYS-01', 'System Equivalence', 'Two manifestations are equivalent when all behavior verifications and hard policies pass and the performance budget holds.', { constraints: ['Soft policy violations do not break equivalence'], verification: [{ kind: 'command', command: 'make equivalence' }] }));
  g.link('EQ-SYS-01', 'verified_by', ...pipes.slice(2));
  const pols = POLS.slice(0, nPol);
  for (const [k, t, sev, st, cmd] of pols) g.add(con('policy', 'POL-' + k, t, st, { severity: sev, verification: [{ kind: 'command', command: cmd }] }));
  // features and per-feature contracts
  const fs = [], areaOf = [];
  for (let i = 0; i < features; i++) {
    const area = AREAS[i % AREAS.length], [pc, pn] = QP[Math.floor(i / AREAS.length)];
    const code = pc + area.code, a = { ...area, name: pn + area.name };
    g.add(grp('feature', code, a.name, `${a.name} capability: ${a.nouns.join(', ')}.`));
    g.link(code, 'depends_on', 'PLATFORM'); if (r() < 0.6) g.link(code, 'depends_on', 'DATA'); if (r() < 0.6) g.link(code, 'depends_on', 'UI-KIT');
    for (let k = cnt(r, cross); k > 0 && i; k--) g.link(code, 'depends_on', fs[Math.floor(r() * i)]);
    fs.push(code); areaOf.push(a);
    const n0 = area.nouns[0], c = [];
    for (let k = 0; k < cnt(r, 1 + rich); k++) {
      const cat = CATS[(i + k) % 4], f = pick(r, DECS[cat])(a.name), id = `DEC-${code}-${pad(k + 1)}`;
      g.add(con('decision', id, f[0], f[1], { category: cat, rationale: f[2] })); g.link(id, 'constrains', code); if (k && r() < 0.5) g.link(id, 'supersedes', `DEC-${code}-${pad(k)}`);
    }
    area.nouns.forEach((n, k) => { if (r() < rich) { const id = `DOM-${code}-${pad(k + 1)}`; g.add(mkDom(id, a, n)); g.link(id, 'constrains', code); } });
    if (r() < rich) { const id = `DM-${code}-01`; g.add(mkDm(id, a, n0)); g.link(id, 'depends_on', 'DATA'); g.link('DATA', 'contains', id); }
    if (r() < rich) { const id = `API-${code}-01`; g.add(mkApi(id, a, n0)); if (g.get(`DM-${code}-01`)) g.link(id, 'depends_on', `DM-${code}-01`); }
    if (r() < rich * 0.8) { const id = `UI-${code}-01`; g.add(mkUi(id, a, n0)); g.link(id, 'verified_by', pipes[3]); }
  }
  // policies constrain layers and a share of features
  pols.forEach(([k], i) => { const id = 'POL-' + k; if (i < 4) g.link(id, 'constrains', ['PLATFORM', 'DATA', 'UI-KIT', 'OPS'][i]); const m = Math.max(1, Math.ceil(features / (3 + (i % 5)))); for (let j = 0; j < m; j++) g.link(id, 'constrains', pick(r, fs)); });
  // behaviors fill the remaining budget
  const left = total - g.size; if (left < features) throw new Error(`${dir}: total too small (${left} behaviors left)`);
  const prev = [];
  fs.forEach((code, i) => {
    const count = Math.floor(left / features) + (i < left % features ? 1 : 0);
    const bs = addBehaviors(g, r, code, areaOf[i], count, i, prev, { cross, chain }); prev.push(bs);
    const dom = (n) => { const k = areaOf[i].nouns.indexOf(n); return g.get(`DOM-${code}-${pad(k + 1)}`) && `DOM-${code}-${pad(k + 1)}`; };
    for (const b of bs) {
      g.link(b.id, 'implements', dom(b.noun)); if (r() < 0.25) g.link(b.id, 'implements', g.get(`API-${code}-01`) && `API-${code}-01`);
      if (r() < 0.05) g.link(b.id, 'verified_by', pick(r, pipes));
      if (r() < 0.08 + 0.1 * cross) { const d = g.get(`DEC-${code}-01`); if (d) g.link(b.id, 'depends_on', d.id); }
      if (extraImpl && r() < extraImpl) { const j = Math.floor(r() * fs.length), dd = `DOM-${fs[j]}-01`; if (g.get(dd)) g.link(b.id, 'implements', dd); }
    }
    for (let k = 1; k <= 2; k++) { const d = g.get(`DEC-${code}-${pad(k)}`); if (d && bs.length) g.link(d.id, 'constrains', pick(r, bs).id); }
  });
  return { dir, title: name, description: descr, g };
}

// ---------- 05 data-model / api heavy (~80): Clinic ----------
function clinic() {
  const g = new G(), r = rng(5);
  const E = [['patient', ['full_name text', 'date_of_birth date', 'email text', 'phone text'], []], ['provider', ['full_name text', 'specialty text', 'licence_no text'], []], ['location', ['name text', 'address text', 'timezone text'], []], ['room', ['label text', 'capacity int'], ['location']], ['service', ['name text', 'duration_min int', 'price_minor bigint'], []], ['appointment', ['starts_at timestamptz', 'ends_at timestamptz', 'status text'], ['patient', 'provider', 'room', 'service']], ['insurance plan', ['name text', 'payer_code text'], []], ['coverage', ['member_no text', 'valid_from date', 'valid_to date'], ['patient', 'insurance plan']], ['visit note', ['body text', 'signed_at timestamptz'], ['appointment', 'provider']], ['medication', ['name text', 'form text', 'strength text'], []], ['prescription', ['dose text', 'refills int'], ['patient', 'provider', 'medication']], ['lab order', ['panel_code text', 'status text'], ['patient', 'provider']], ['invoice', ['total_minor bigint', 'currency text', 'status text'], ['appointment', 'coverage']], ['payment', ['amount_minor bigint', 'method text', 'paid_at timestamptz'], ['invoice']]];
  g.add(grp('layer', 'DATA', 'Data Layer', 'Relational schema for the clinic platform.'));
  g.add(con('decision', 'DEC-DATA-01', 'PostgreSQL With Row-Level Security', 'All tables live in PostgreSQL and enforce tenant isolation with row-level security policies.', { category: 'stack', rationale: 'Tenant isolation must hold even if application code forgets a filter.' }));
  g.link('DATA', 'contains', 'DEC-DATA-01'); g.link('DEC-DATA-01', 'constrains', 'DATA');
  const id = (p, n) => `${p}-${n.replace(/ /g, '-').toUpperCase()}`;
  for (const [n, cols, fks] of E) {
    const tn = snake(n) + 's';
    g.add(con('data_model', id('DM', n), `${title(n)} Table`, `Table \`${tn}\` has columns id uuid primary key, ${cols.join(', ')}, created_at timestamptz and updated_at timestamptz.`, { constraints: fks.map((f) => `${snake(n)}.${snake(f)}_id references ${snake(f)}s(id) with ON DELETE RESTRICT`).concat(['Row-level security restricts rows to the current tenant']), verification: [`psql -c "\\d ${tn}"`] }));
    g.link('DATA', 'contains', id('DM', n)); g.link(id('DM', n), 'depends_on', ...fks.map((f) => id('DM', f)));
    g.add(mkApi(id('API', n), { name: 'Clinic' }, n));
    g.link(id('API', n), 'depends_on', id('DM', n));
  }
  const EV = [['appointment booked', 'appointment'], ['appointment cancelled', 'appointment'], ['visit note signed', 'visit note'], ['prescription issued', 'prescription'], ['lab result received', 'lab order'], ['invoice paid', 'invoice']];
  for (const [e, n] of EV) {
    const i = `API-EVT-${e.replace(/ /g, '-').toUpperCase()}`;
    g.add(con('api_contract', i, `${title(e)} Event`, `The ${e} event is published as JSON with fields id, tenant_id, occurred_at and the ${n} id.`, { constraints: ['Events are delivered at least once', 'Payloads never include free-text clinical content'], verification: [{ kind: 'command', command: `npm run test:contract -- ${kebab(e)}` }] }));
    g.link(i, 'depends_on', id('DM', n));
  }
  const DOM = [['SLOT', 'Appointment Slot', 'A slot is a bookable interval of one provider in one room; slots of the same provider never overlap.'], ['ENC', 'Encounter', 'An encounter is the clinical record of one appointment, from check-in to signed visit note.'], ['REF', 'Referral', 'A referral asks another provider to see a patient and carries the referring provider and reason.'], ['CONS', 'Consent', 'Consent records which data categories a patient allowed which parties to see, with validity dates.'], ['TRIAGE', 'Triage Level', 'Triage level is an ordinal urgency from 1 to 5 assigned at intake.'], ['CLAIM', 'Insurance Claim', 'A claim bills part of an invoice to a coverage and follows submitted, accepted, rejected or paid.']];
  for (const [k, t, st] of DOM) g.add(con('domain', 'DOM-' + k + '-01', t, st));
  const FE = [['SCHED', 'Scheduling', 'Booking and managing appointments.'], ['RECORDS', 'Clinical Records', 'Notes, prescriptions and lab orders.'], ['BILLING', 'Billing', 'Invoices, payments and insurance claims.'], ['PORTAL', 'Patient Portal', 'Self-service access for patients.']];
  for (const [c, t, d] of FE) { g.add(grp('feature', c, t, d)); g.link(c, 'depends_on', 'DATA'); }
  g.link('RECORDS', 'depends_on', 'SCHED'); g.link('BILLING', 'depends_on', 'SCHED'); g.link('PORTAL', 'depends_on', 'SCHED', 'RECORDS');
  const B = {
    SCHED: [['Book Appointment', 'When a user picks a free slot and confirms, the system creates an appointment and emits an appointment booked event.', 'API-APPOINTMENT', 'DOM-SLOT-01'], ['Prevent Double Booking', 'When two users book the same slot concurrently, exactly one succeeds and the other receives a conflict error.', 'API-APPOINTMENT', 'DOM-SLOT-01', 1], ['Cancel Appointment', 'When a user cancels an appointment more than 24 hours ahead, the slot is released and a cancelled event is emitted.', 'API-APPOINTMENT', null, 1], ['Reschedule Appointment', 'When a user moves an appointment to another free slot, the old slot is released atomically.', 'API-APPOINTMENT', 'DOM-SLOT-01', 1], ['List Provider Availability', 'When a user opens a provider calendar, free slots for the next 14 days are listed.', 'API-PROVIDER', 'DOM-SLOT-01'], ['Send Appointment Reminder', 'When an appointment is 24 hours away, the patient receives a reminder through their preferred channel.', 'API-EVT-APPOINTMENT-BOOKED', null, 1]],
    RECORDS: [['Write Visit Note', 'When a provider saves a visit note, it is stored as a draft linked to the appointment.', 'API-VISIT-NOTE', 'DOM-ENC-01'], ['Sign Visit Note', 'When a provider signs a visit note, it becomes immutable and a note signed event is emitted.', 'API-EVT-VISIT-NOTE-SIGNED', 'DOM-ENC-01', 1], ['Issue Prescription', 'When a provider issues a prescription, it is stored and sent to the selected pharmacy.', 'API-PRESCRIPTION', null], ['Order Lab Panel', 'When a provider orders a lab panel, a lab order is created with status ordered.', 'API-LAB-ORDER', null], ['Record Lab Result', 'When a lab result arrives, the order status becomes resulted and the provider is notified.', 'API-EVT-LAB-RESULT-RECEIVED', null, 3], ['Create Referral', 'When a provider refers a patient, the receiving provider sees the referral in their inbox.', 'API-PATIENT', 'DOM-REF-01']],
    BILLING: [['Generate Invoice', 'When an appointment is marked complete, an invoice for the service price is generated.', 'API-INVOICE', null], ['Apply Coverage', 'When a patient has valid coverage on the appointment date, the insured portion is moved to an insurance claim.', 'API-COVERAGE', 'DOM-CLAIM-01', 0], ['Submit Claim', 'When a claim is submitted, it is sent to the payer and set to submitted.', 'API-INSURANCE-PLAN', 'DOM-CLAIM-01', 1], ['Record Payment', 'When a payment is recorded against an invoice, the open balance is reduced and a paid event is emitted at zero.', 'API-PAYMENT', null, 0], ['Refund Payment', 'When an administrator refunds a payment, a negative payment is recorded and the invoice reopens.', 'API-PAYMENT', null, 3]],
    PORTAL: [['Patient Login', 'When a patient authenticates with a verified phone number, the portal shows their upcoming appointments.', 'API-PATIENT', null], ['Download Visit Summary', 'When a patient requests a visit summary, a PDF of the signed note is downloaded.', 'API-VISIT-NOTE', 'DOM-CONS-01'], ['Manage Consent', 'When a patient changes a consent switch, the consent record is updated with effective date.', 'API-PATIENT', 'DOM-CONS-01'], ['Pay Invoice Online', 'When a patient pays an open invoice by card, a payment is recorded and a receipt is emailed.', 'API-PAYMENT', null]],
  };
  const idx = {};
  for (const [f, rows] of Object.entries(B)) rows.forEach(([t, e, api, dom, dep], i) => {
    const bid = `${f}-${pad(i + 1)}`; g.add(beh(bid, t, e)); g.link(f, 'contains', bid); g.link(bid, 'implements', api, dom || null);
    if (dep !== undefined && dep !== null) g.link(bid, 'depends_on', `${f}-${pad(dep + 1)}`); else if (i === 0 && f !== 'SCHED') g.link(bid, 'depends_on', 'SCHED-01');
    idx[bid] = 1;
  });
  g.link('API-EVT-APPOINTMENT-BOOKED', 'depends_on', 'API-APPOINTMENT');
  const dec = [['DEC-CLIN-01', 'Cursor Pagination Everywhere', 'interface', 'Every list endpoint uses opaque cursors and a limit capped at 200.', 'Offsets drift while appointments change.', ['API-APPOINTMENT', 'API-PATIENT']], ['DEC-CLIN-02', 'FHIR-Aligned Naming', 'interface', 'Resource and field names follow HL7 FHIR vocabulary where an equivalent exists.', 'Eases later integration with hospital systems.', ['API-PATIENT', 'API-PRESCRIPTION', 'API-LAB-ORDER']], ['DEC-CLIN-03', 'Append-Only Clinical Notes', 'pattern', 'Signed visit notes are never updated; amendments are new rows referencing the original.', 'Medico-legal requirements demand an intact history.', ['API-VISIT-NOTE']], ['DEC-CLIN-04', 'UTC Timestamps', 'pattern', 'All timestamps are stored in UTC and rendered in the location timezone.', 'Clinics in several timezones book against each other.', ['DM-APPOINTMENT', 'DM-LOCATION']]];
  for (const [i, t, cat, st, why, c] of dec) { g.add(con('decision', i, t, st, { category: cat, rationale: why })); g.link(i, 'constrains', ...c); }
  for (const [k, t, sev, st] of [['PHI-01', 'PHI Encrypted At Rest', 'hard', 'Columns holding protected health information are encrypted with per-tenant keys.'], ['PHI-02', 'PHI Access Audited', 'hard', 'Every read of a clinical record writes an audit row with user, purpose and time.'], ['API-01', 'Backward Compatible Changes', 'soft', 'Published API contracts change only additively within a major version.']]) { g.add(con('policy', 'POL-' + k, t, st, { severity: sev, verification: [{ kind: 'policy', ruleId: 'POL-' + k }] })); }
  g.link('POL-PHI-01', 'constrains', 'DATA'); g.link('POL-PHI-02', 'constrains', 'RECORDS', 'PORTAL'); g.link('POL-API-01', 'constrains', 'SCHED', 'RECORDS', 'BILLING', 'PORTAL');
  for (const [i, t, st, v, d] of [['FND-DB-01', 'Schema Migrations', 'migrations/ holds ordered, forward-only SQL files applied by `make migrate`.', ['test -d migrations'], 'DEC-DATA-01'], ['FND-API-01', 'OpenAPI Source', 'api/openapi.yaml exists and is linted in CI.', ['test -f api/openapi.yaml', 'npx spectral lint api/openapi.yaml'], 'DEC-CLIN-02']]) { g.add(con('foundation', i, t, st, { verification: v })); g.link(i, 'depends_on', d); }
  g.link('DATA', 'depends_on', 'FND-DB-01');
  return { dir: '05-data-api-heavy', title: 'Clinic Platform (data model and API heavy)', description: 'Data models, REST and event contracts, domain concepts and behaviors for a clinic system.', g };
}

// ---------- 06 design tokens / UI contracts (~100): Design system ----------
function designSystem() {
  const g = new G();
  g.add(grp('layer', 'TOKENS', 'Design Tokens', 'Foundational values every component consumes.'));
  for (const [c, t, d] of [['DS-INPUT', 'Input Components', 'Form controls and fields.'], ['DS-OVERLAY', 'Overlay Components', 'Dialogs, popovers and transient messages.'], ['DS-LAYOUT', 'Layout And Navigation', 'Structure, navigation and data display.']]) g.add(grp('feature', c, t, d));
  g.add(con('artifact', 'ART-FIGMA-01', 'Figma Token Export (Pinned)', 'Pinned export of the Figma variable collections.', { artifact: { sha256: sha('ART-FIGMA-01'), source: 'figma://file/design-system?node-id=variables', format: 'tokens-studio-json' }, verification: ['specgraph verify-artifacts --id ART-FIGMA-01'] }));
  g.add(con('artifact', 'ART-ICONS-01', 'Icon Set (Pinned)', 'Pinned SVG sprite of the 240 product icons.', { artifact: { sha256: sha('ART-ICONS-01'), source: 'https://assets.example.com/icons-v3.svg', format: 'svg-sprite' }, verification: ['specgraph verify-artifacts --id ART-ICONS-01'] }));
  const T = [
    ['COLOR', 'Brand Colours', 'Brand-500 is #3b5bdb, brand-600 #364fc7 and brand-100 #edf2ff.'], ['COLOR', 'Neutral Scale', 'Neutral steps 50 to 900 run from #f8f9fa to #212529 in ten even luminance steps.'], ['COLOR', 'Success Colours', 'Success text is #2b8a3e on #ebfbee.'], ['COLOR', 'Warning Colours', 'Warning text is #e67700 on #fff9db.'], ['COLOR', 'Danger Colours', 'Danger text is #c92a2a on #fff5f5.'], ['COLOR', 'Info Colours', 'Info text is #1971c2 on #e7f5ff.'], ['COLOR', 'Surface Colours', 'Surface-base is neutral-50, surface-raised is white and surface-overlay is white at 96 percent.'], ['COLOR', 'Text Colours', 'Text-primary is neutral-900, text-secondary neutral-600 and text-disabled neutral-400.'], ['COLOR', 'Border Colours', 'Border-subtle is neutral-200 and border-strong neutral-400.'], ['COLOR', 'Focus Ring', 'Focus ring is a 2px solid brand-500 outline with 2px offset.'],
    ['TYPE', 'Font Families', 'Sans is Inter with system fallbacks; mono is JetBrains Mono.'], ['TYPE', 'Type Scale', 'Sizes are 12, 14, 16, 20, 24, 32 and 40 px on a 1.25 modular ratio.'], ['TYPE', 'Font Weights', 'Regular is 400, medium 500 and semibold 600.'], ['TYPE', 'Line Heights', 'Body line height is 1.5; headings use 1.2.'], ['TYPE', 'Letter Spacing', 'Uppercase labels use 0.04em tracking; other text uses none.'],
    ['SPACE', 'Spacing Scale', 'Spacing steps are 4, 8, 12, 16, 24, 32, 48 and 64 px.'], ['SPACE', 'Control Heights', 'Controls are 32, 40 or 48 px tall for small, medium and large.'], ['SPACE', 'Container Widths', 'Content containers are capped at 640, 960 and 1200 px.'],
    ['SHAPE', 'Radius Scale', 'Radii are 2, 4, 8 and 9999 px.'], ['SHAPE', 'Border Widths', 'Borders are 1 px; focus and selection use 2 px.'],
    ['ELEV', 'Shadow Low', 'Low shadow is 0 1px 2px rgba(0,0,0,0.08).'], ['ELEV', 'Shadow Medium', 'Medium shadow is 0 4px 12px rgba(0,0,0,0.12).'], ['ELEV', 'Shadow High', 'High shadow is 0 12px 32px rgba(0,0,0,0.18).'], ['ELEV', 'Z-Index Layers', 'Layers are dropdown 1000, sticky 1100, overlay 1200, modal 1300 and toast 1400.'],
    ['MOTION', 'Durations', 'Durations are 100, 200 and 300 ms.'], ['MOTION', 'Easing Curves', 'Standard easing is cubic-bezier(0.2, 0, 0, 1); exit easing is cubic-bezier(0.4, 0, 1, 1).'], ['MOTION', 'Reduced Motion', 'When prefers-reduced-motion is set, transitions are limited to opacity at 100 ms.'],
    ['BP', 'Breakpoints', 'Breakpoints are 480, 768, 1024 and 1440 px.'], ['BP', 'Density Modes', 'Compact density reduces control heights and spacing by one step.'], ['COLOR', 'Dark Theme Mapping', 'Dark theme inverts neutral steps and lowers brand-500 luminance by 10 percent.'], ['COLOR', 'Data Visualisation Palette', 'Eight categorical colours with at least 3:1 contrast against surface-base.'], ['TYPE', 'Code Block Style', 'Code blocks use mono at 13 px on neutral-100 with 8 px radius.'], ['MOTION', 'Skeleton Shimmer', 'Skeleton shimmer cycles every 1.4 s and stops under reduced motion.'],
  ];
  const tid = [];
  T.forEach(([g2, t, st], i) => {
    const id = `DT-${g2}-${pad(T.slice(0, i).filter((x) => x[0] === g2).length + 1)}`; tid.push([g2, id]);
    g.add(con('design_token', id, t, st, { constraints: ['Components reference this token and never copy its literal values'], verification: [{ kind: 'observation', description: `Stylelint reports no literals duplicating ${t.toLowerCase()}` }], ...(g2 === 'COLOR' || g2 === 'TYPE' ? { pins: [{ id: g2 === 'COLOR' ? 'ART-FIGMA-01' : 'ART-FIGMA-01', sha256: sha('ART-FIGMA-01') }] } : {}) }));
    g.link('TOKENS', 'contains', id); if (g2 === 'COLOR' || g2 === 'TYPE') g.link(id, 'derived_from', 'ART-FIGMA-01');
  });
  const tk = (g2, n) => tid.filter((x) => x[0] === g2).map((x) => x[1]).slice(0, n);
  const C = [
    ['BUTTON', 'Button', 'DS-INPUT', 'Buttons come in primary, secondary, ghost and danger variants and small, medium and large sizes; disabled buttons are not focusable.', ['COLOR', 'SPACE', 'SHAPE']], ['ICONBTN', 'Icon Button', 'DS-INPUT', 'Icon buttons are square, require an aria-label and use the icon set.', ['COLOR', 'SPACE'], ['BUTTON']], ['INPUT', 'Text Input', 'DS-INPUT', 'Text inputs show default, hover, focus, error and disabled states with an inline error message slot.', ['COLOR', 'TYPE', 'SPACE']], ['TEXTAREA', 'Textarea', 'DS-INPUT', 'Textareas auto-grow up to ten rows and then scroll.', ['COLOR', 'TYPE'], ['INPUT']], ['SELECT', 'Select', 'DS-INPUT', 'Selects open a listbox, support type-ahead and close on Escape.', ['COLOR', 'ELEV'], ['INPUT']], ['CHECKBOX', 'Checkbox', 'DS-INPUT', 'Checkboxes support checked, unchecked and indeterminate states with a 24 px hit area.', ['COLOR', 'SHAPE']], ['RADIO', 'Radio Group', 'DS-INPUT', 'Radio groups allow one selection and arrow-key navigation.', ['COLOR', 'SHAPE']], ['SWITCH', 'Switch', 'DS-INPUT', 'Switches toggle immediately and expose role=switch.', ['COLOR', 'MOTION']], ['SLIDER', 'Slider', 'DS-INPUT', 'Sliders support keyboard steps of 1 and 10 and show the value in a tooltip.', ['COLOR', 'SPACE'], ['TOOLTIP']], ['FIELD', 'Form Field', 'DS-INPUT', 'A form field pairs a label, control, hint and error message with correct aria wiring.', ['TYPE', 'SPACE'], ['INPUT']], ['COMBOBOX', 'Combobox', 'DS-INPUT', 'Comboboxes filter options as the user types and announce result counts.', ['COLOR', 'ELEV'], ['INPUT', 'POPOVER']], ['DATEPICK', 'Date Picker', 'DS-INPUT', 'Date pickers accept typed ISO dates or a calendar popup with month navigation.', ['COLOR', 'SPACE'], ['INPUT', 'POPOVER']], ['UPLOAD', 'File Upload', 'DS-INPUT', 'File uploads accept drag and drop and show per-file progress.', ['COLOR', 'SPACE'], ['BUTTON', 'PROGRESS']],
    ['MODAL', 'Modal Dialog', 'DS-OVERLAY', 'Modals trap focus, close on Escape and restore focus to the trigger.', ['ELEV', 'MOTION', 'COLOR']], ['DRAWER', 'Drawer', 'DS-OVERLAY', 'Drawers slide from an edge, trap focus and support three widths.', ['ELEV', 'MOTION'], ['MODAL']], ['POPOVER', 'Popover', 'DS-OVERLAY', 'Popovers anchor to a trigger, flip when clipped and close on outside click.', ['ELEV', 'SHAPE']], ['TOOLTIP', 'Tooltip', 'DS-OVERLAY', 'Tooltips appear after 400 ms of hover or on focus and never contain interactive content.', ['ELEV', 'TYPE']], ['TOAST', 'Toast', 'DS-OVERLAY', 'Toasts auto-dismiss after 5 seconds unless they contain an action, and are announced politely.', ['ELEV', 'MOTION', 'COLOR']], ['DROPDOWN', 'Dropdown Menu', 'DS-OVERLAY', 'Dropdown menus open from a button and support arrow-key navigation and typeahead.', ['ELEV', 'COLOR'], ['POPOVER']], ['ALERT', 'Alert', 'DS-OVERLAY', 'Alerts carry a severity icon, title and optional action, and use role=alert for errors.', ['COLOR', 'SPACE']], ['CONFIRM', 'Confirm Dialog', 'DS-OVERLAY', 'Confirm dialogs name the action in the confirm button and focus the safe option first.', ['COLOR', 'SPACE'], ['MODAL', 'BUTTON']],
    ['CARD', 'Card', 'DS-LAYOUT', 'Cards group related content with optional header, media and footer slots.', ['ELEV', 'SHAPE', 'SPACE']], ['TABLE', 'Data Table', 'DS-LAYOUT', 'Tables support sortable headers, sticky headers and row selection with keyboard access.', ['TYPE', 'COLOR', 'SPACE']], ['PAGER', 'Pagination', 'DS-LAYOUT', 'Pagination shows page links with ellipsis and previous/next buttons.', ['SPACE', 'TYPE'], ['BUTTON']], ['TABS', 'Tabs', 'DS-LAYOUT', 'Tabs follow the WAI-ARIA tabs pattern with automatic activation.', ['COLOR', 'MOTION']], ['ACCORD', 'Accordion', 'DS-LAYOUT', 'Accordions animate height changes and allow single or multiple open panels.', ['MOTION', 'SPACE']], ['NAVBAR', 'Navigation Bar', 'DS-LAYOUT', 'The navigation bar collapses into a drawer below 768 px.', ['BP', 'COLOR'], ['DRAWER', 'ICONBTN']], ['SIDEBAR', 'Sidebar', 'DS-LAYOUT', 'The sidebar supports nested items and a collapsed icon-only mode.', ['SPACE', 'COLOR'], ['ICONBTN']], ['CRUMBS', 'Breadcrumbs', 'DS-LAYOUT', 'Breadcrumbs truncate the middle items on narrow screens.', ['TYPE', 'SPACE']], ['BADGE', 'Badge', 'DS-LAYOUT', 'Badges show a count or status and cap counts at 99+.', ['COLOR', 'SHAPE']], ['AVATAR', 'Avatar', 'DS-LAYOUT', 'Avatars fall back from image to initials and are 24, 32 or 48 px.', ['SHAPE', 'COLOR']], ['SPINNER', 'Spinner', 'DS-LAYOUT', 'Spinners are announced with role=status and stop under reduced motion.', ['MOTION', 'COLOR']], ['SKELETON', 'Skeleton', 'DS-LAYOUT', 'Skeletons mirror the layout of the content they replace.', ['MOTION', 'COLOR']], ['PROGRESS', 'Progress Bar', 'DS-LAYOUT', 'Progress bars show determinate or indeterminate progress with an accessible value.', ['COLOR', 'SHAPE']], ['EMPTY', 'Empty State', 'DS-LAYOUT', 'Empty states pair an illustration, a sentence and a primary action.', ['TYPE', 'SPACE'], ['BUTTON']], ['LINK', 'Link', 'DS-LAYOUT', 'Links are underlined by default and mark external destinations with an icon.', ['COLOR', 'TYPE']], ['TAG', 'Tag', 'DS-LAYOUT', 'Tags may be removable and truncate after 24 characters.', ['COLOR', 'SHAPE']], ['DIVIDER', 'Divider', 'DS-LAYOUT', 'Dividers use border-subtle and are hidden from assistive technology unless they separate regions.', ['COLOR', 'SPACE']], ['MENUBAR', 'Context Menu', 'DS-OVERLAY', 'Context menus open on right click or the menu key at the pointer or focus position.', ['ELEV', 'COLOR'], ['DROPDOWN']], ['BANNER', 'Banner', 'DS-OVERLAY', 'Banners sit above the page header, persist until dismissed and use role=region.', ['COLOR', 'SPACE'], ['ALERT']], ['CALENDAR', 'Calendar Grid', 'DS-INPUT', 'Calendar grids support arrow-key date navigation and disabled date ranges.', ['COLOR', 'SPACE']], ['RATING', 'Rating', 'DS-INPUT', 'Ratings accept half steps by keyboard and expose the value as text.', ['COLOR', 'SPACE']], ['SEGMENT', 'Segmented Control', 'DS-INPUT', 'Segmented controls behave as a radio group with button styling.', ['COLOR', 'SHAPE'], ['RADIO']],
    ['STEPPER', 'Stepper', 'DS-LAYOUT', 'Steppers show completed, current and upcoming steps and are keyboard navigable.', ['COLOR', 'TYPE']],
  ];
  const ids = {};
  for (const [k, t, f] of C) { ids[k] = `UI-${k}-01`; }
  for (const [k, t, f, st, toks, deps = []] of C) {
    const id = ids[k];
    g.add(con('ui_contract', id, `${t} Contract`, st, { constraints: ['All visual values come from design tokens', 'Every interactive state is reachable by keyboard'], verification: [{ kind: 'observation', description: `${t} stories render all states without console errors` }, `npm run test:a11y -- ${k.toLowerCase()}`] }));
    g.link(f, 'contains', id); g.link(id, 'depends_on', ...deps.map((d) => ids[d]), 'TOKENS');
    for (const gr of toks) g.link(tid.find((x) => x[0] === gr)[1], 'constrains', id);
  }
  g.link('UI-ICONBTN-01', 'depends_on', 'ART-ICONS-01');
  for (const f of ['DS-INPUT', 'DS-OVERLAY', 'DS-LAYOUT']) g.link(f, 'depends_on', 'TOKENS');
  g.link('DS-OVERLAY', 'depends_on', 'DS-INPUT');
  const BH = [['DS-INPUT', 'Focus Ring Visible', 'When any form control receives keyboard focus, the focus ring token is rendered around it.', ['UI-INPUT-01', 'UI-BUTTON-01']], ['DS-INPUT', 'Validation Message Announced', 'When a form field becomes invalid, its error message is announced by screen readers.', ['UI-FIELD-01']], ['DS-INPUT', 'Disabled Controls Skipped', 'When tabbing through a form, disabled controls are skipped.', ['UI-BUTTON-01']], ['DS-OVERLAY', 'Escape Closes Overlay', 'When the user presses Escape in an open overlay, the topmost overlay closes.', ['UI-MODAL-01', 'UI-POPOVER-01']], ['DS-OVERLAY', 'Focus Returns To Trigger', 'When an overlay closes, focus returns to the element that opened it.', ['UI-MODAL-01']], ['DS-OVERLAY', 'Toast Stack Order', 'When several toasts are shown, the newest appears nearest the screen edge and at most three are visible.', ['UI-TOAST-01']], ['DS-LAYOUT', 'Table Row Selection', 'When the user presses Space on a focused row, the row selection toggles.', ['UI-TABLE-01']], ['DS-LAYOUT', 'Responsive Navigation', 'When the viewport narrows below 768 px, the navigation collapses to a menu button.', ['UI-NAVBAR-01']], ['DS-LAYOUT', 'Theme Switch', 'When the user toggles dark mode, all components restyle without a reload.', ['UI-CARD-01']], ['DS-LAYOUT', 'Reduced Motion Respected', 'When the system requests reduced motion, animations are replaced by opacity changes.', ['UI-SPINNER-01', 'UI-SKELETON-01']]];
  BH.forEach(([f, t, e, imp], i) => { const id = `${f}-${pad(i + 1)}`; g.add(beh(id, t, e)); g.link(f, 'contains', id); g.link(id, 'implements', ...imp); });
  for (const [k, t, sev, st, v, c] of [['A11Y-01', 'Colour Contrast AA', 'hard', 'Text and interactive boundaries meet WCAG AA contrast against their backgrounds.', 'npx axe-core-cli http://localhost:6006', ['DS-INPUT', 'DS-OVERLAY', 'DS-LAYOUT']], ['MOTION-01', 'Motion Is Optional', 'hard', 'No information is conveyed by motion alone and all motion honours prefers-reduced-motion.', 'npm run test:motion', ['DS-OVERLAY']], ['BUNDLE-01', 'Component Bundle Budget', 'soft', 'Each component adds less than 6 kB gzipped to a consuming bundle.', 'npm run size-limit', ['DS-LAYOUT']], ['API-01', 'Stable Component Props', 'soft', 'Prop names and variants only change in major releases.', 'npm run test:api-surface', ['DS-INPUT']]]) { g.add(con('policy', 'POL-' + k, t, st, { severity: sev, verification: [{ kind: 'command', command: v }] })); g.link('POL-' + k, 'constrains', ...c); }
  for (const [i, t, cat, st, why, c] of [['DEC-DS-01', 'Headless Primitives', 'architecture', 'Components wrap Radix primitives for behavior and add styling through tokens.', 'Accessibility semantics are hard to get right and well solved upstream.', ['DS-OVERLAY', 'DS-INPUT']], ['DEC-DS-02', 'CSS Custom Properties For Tokens', 'interface', 'Tokens are published as CSS custom properties on :root and [data-theme].', 'Runtime theming without rebuilds.', ['TOKENS']], ['DEC-DS-03', 'Storybook As Spec Surface', 'stack', 'Every component has a Storybook story per state, used for visual regression.', 'Stories double as living documentation and test fixtures.', ['DS-LAYOUT']]]) { g.add(con('decision', i, t, st, { category: cat, rationale: why })); g.link(i, 'constrains', ...c); }
  g.link('TOKENS', 'depends_on', 'ART-FIGMA-01');
  return { dir: '06-design-system', title: 'Design System (tokens and UI contracts)', description: 'Design tokens derived from pinned artifacts, 40 UI component contracts and accessibility behaviors.', g };
}

// ---------- 07 pipeline / artifact / equivalence (~150): Data platform delivery ----------
function pipeline() {
  const g = new G(), r = rng(7);
  const ST = [['CHECKOUT', 'Checkout Source', []], ['INSTALL', 'Install Dependencies', ['CHECKOUT'], ['LOCK']], ['LINT', 'Lint', ['INSTALL']], ['TYPES', 'Type Check', ['INSTALL']], ['UNIT', 'Unit Tests', ['INSTALL'], ['FIXT']], ['BUILD', 'Build Packages', ['LINT', 'TYPES', 'UNIT']], ['IMAGE', 'Build Container Image', ['BUILD'], ['BASE']], ['SBOM', 'Generate SBOM', ['IMAGE']], ['VULN', 'Vulnerability Scan', ['IMAGE'], ['VULNDB']], ['LICENCE', 'Licence Scan', ['SBOM'], ['LICALLOW']], ['SIGN', 'Sign Image', ['VULN', 'LICENCE']], ['SCHEMA', 'Schema Migration Check', ['BUILD'], ['SCHEMAS']], ['CONTRACT', 'Data Contract Tests', ['BUILD'], ['REGISTRY', 'OPENAPI']], ['INTEG', 'Integration Tests', ['IMAGE', 'SCHEMA'], ['FIXT']], ['GOLDEN', 'Golden Dataset Diff', ['INTEG'], ['GOLD1', 'GOLD2', 'GOLD3']], ['LOAD', 'Load Test', ['INTEG'], ['K6']], ['STAGE', 'Deploy To Staging', ['SIGN', 'GOLDEN', 'CONTRACT'], ['TFPLAN']], ['SMOKE', 'Smoke Test Staging', ['STAGE']], ['CHAOS', 'Chaos Experiments', ['SMOKE'], ['CHAOSCFG']], ['COST', 'Cost Estimate', ['STAGE'], ['TFPLAN']], ['CANARY', 'Canary Release', ['SMOKE', 'LOAD', 'CHAOS'], ['SLO']], ['PROMOTE', 'Promote To Production', ['CANARY', 'COST']], ['VERIFY', 'Post-Deploy Verification', ['PROMOTE']], ['ROLLBACK', 'Rollback Drill', ['STAGE']], ['BACKUP', 'Backup Restore Check', ['STAGE']], ['DOCS', 'Build Documentation', ['BUILD'], ['OPENAPI']], ['NOTES', 'Draft Release Notes', ['PROMOTE']], ['PUBLISH', 'Publish Packages', ['SIGN', 'DOCS']], ['ARCHIVE', 'Archive Evidence Bundle', ['VERIFY', 'PUBLISH', 'NOTES']]];
  const AR = [['LOCK', 'Dependency Lockfile', 'pnpm-lock.yaml', 'lockfile'], ['FIXT', 'Test Fixtures', 'tests/fixtures.tar.zst', 'tar.zst'], ['BASE', 'Base Image Digest', 'registry.example.com/base@sha256', 'oci-digest'], ['VULNDB', 'Vulnerability Database Snapshot', 's3://sec/vulndb-2026-03.db', 'sqlite'], ['LICALLOW', 'Licence Allowlist', 'policy/licences.json', 'json'], ['SCHEMAS', 'Warehouse Schema Snapshot', 'warehouse/schema.sql', 'sql'], ['REGISTRY', 'Schema Registry Export', 's3://data/registry-export.json', 'json'], ['OPENAPI', 'OpenAPI Document', 'api/openapi.yaml', 'openapi'], ['GOLD1', 'Golden Dataset Orders', 's3://golden/orders-v4.parquet', 'parquet'], ['GOLD2', 'Golden Dataset Customers', 's3://golden/customers-v4.parquet', 'parquet'], ['GOLD3', 'Golden Dataset Events', 's3://golden/events-v4.parquet', 'parquet'], ['K6', 'Load Scenarios', 'perf/scenarios.js', 'k6'], ['TFPLAN', 'Terraform Plan Baseline', 'infra/plan.baseline.json', 'terraform-plan'], ['CHAOSCFG', 'Chaos Experiment Set', 'chaos/experiments.yaml', 'yaml'], ['SLO', 'SLO Definitions', 'ops/slo.yaml', 'yaml'], ['DBT', 'dbt Project Snapshot', 'warehouse/dbt.tar.zst', 'tar.zst'], ['RUNNER', 'CI Runner Image', 'registry.example.com/runner@sha256', 'oci-digest'], ['SEEDS', 'Seed Data', 'warehouse/seeds.tar.zst', 'tar.zst'], ['ALERTS', 'Alert Rule Pack', 'ops/alerts.yaml', 'yaml'], ['DASH', 'Dashboard Definitions', 'ops/dashboards.json', 'json'], ['TOOLCHAIN', 'Toolchain Versions', '.tool-versions', 'text'], ['TZDATA', 'Timezone Database', 'vendor/tzdata-2026a', 'tzdata'], ['CERTS', 'Trust Store Bundle', 'vendor/ca-bundle.pem', 'pem'], ['GEOIP', 'GeoIP Database Snapshot', 's3://vendor/geoip-2026-03.mmdb', 'mmdb'], ['FXRATES', 'FX Rates Snapshot', 's3://vendor/fx-2026-03-01.csv', 'csv'], ['MASK', 'PII Masking Rules', 'policy/masking.yaml', 'yaml'], ['CHANGELOG', 'Changelog Baseline', 'CHANGELOG.md', 'markdown'], ['HELM', 'Helm Chart Values', 'deploy/values.yaml', 'yaml']];
  g.add(grp('layer', 'BUILD', 'Build And Verify', 'Pipeline stages that build and verify a candidate release.'));
  g.add(grp('layer', 'RELEASE', 'Release And Operate', 'Stages that deploy, observe and archive a release.'));
  const sha1 = new Set(AR.map((a) => a[0]));
  for (const [k, t, src, fmt] of AR) g.add(con('artifact', `ART-${k}`, `${t} (Pinned)`, `Pinned input: ${t.toLowerCase()}.`, { artifact: { sha256: sha('ART-' + k), source: src, format: fmt }, verification: [`specgraph verify-artifacts --id ART-${k}`] }));
  ST.forEach(([k, t, deps, arts = []], i) => {
    const id = `PIPE-${k}`;
    g.add(con('pipeline', id, t, `The ${t.toLowerCase()} stage runs after ${deps.length ? deps.map((d) => d.toLowerCase()).join(' and ') : 'a trigger'} and fails the pipeline on any error.`, { constraints: ['Stage output is stored as an immutable run artifact', 'Retries are limited to two and recorded'], verification: [{ kind: 'command', command: `make stage-${kebab(k)}`, timeoutSeconds: 1800 }], ...(arts.length ? { pins: arts.map((a) => ({ id: 'ART-' + a, sha256: sha('ART-' + a) })) } : {}) }));
    g.link(i < 17 ? 'BUILD' : 'RELEASE', 'contains', id); g.link(id, 'depends_on', ...deps.map((d) => 'PIPE-' + d)); g.link(id, 'derived_from', ...arts.map((a) => 'ART-' + a));
  });
  const EQ = [['BUILD', 'Reproducible Build', 'Two builds of the same commit produce byte-identical container image digests.', ['PIPE-IMAGE', 'PIPE-SIGN']], ['DATA', 'Dataset Equivalence', 'Outputs for the golden datasets match the pinned expectations row for row, ignoring audit columns.', ['PIPE-GOLDEN']], ['API', 'API Equivalence', 'Every operation in the pinned OpenAPI document returns responses that validate against its schema.', ['PIPE-CONTRACT']], ['PERF', 'Performance Equivalence', 'Under the pinned load scenarios the 95th percentile latency is within 10 percent of the baseline.', ['PIPE-LOAD']], ['SEC', 'Security Equivalence', 'No critical vulnerability and no unapproved licence is present in the release.', ['PIPE-VULN', 'PIPE-LICENCE']], ['OPS', 'Operational Equivalence', 'Rollback, backup restore and chaos experiments succeed within their recorded time limits.', ['PIPE-ROLLBACK', 'PIPE-BACKUP', 'PIPE-CHAOS']], ['SCHEMA', 'Schema Equivalence', 'Applying all migrations to an empty database yields the pinned warehouse schema.', ['PIPE-SCHEMA']]];
  for (const [k, t, st, ps] of EQ) { g.add(con('equivalence_contract', `EQ-${k}-01`, t, st, { verification: [{ kind: 'command', command: `make equivalence-${kebab(k)}` }] })); g.link(`EQ-${k}-01`, 'verified_by', ...ps); }
  g.add(con('equivalence_contract', 'EQ-SYS-01', 'System Equivalence', 'Two releases are the same system when every equivalence contract above holds and all hard policies pass.', { verification: [{ kind: 'command', command: 'make equivalence' }] }));
  g.link('EQ-SYS-01', 'depends_on', ...EQ.map((e) => `EQ-${e[0]}-01`)); g.link('EQ-SYS-01', 'verified_by', 'PIPE-ARCHIVE');
  const FE = [['ORCH', 'Orchestration', 'Scheduling and running data pipelines.', ['dag', 'task run', 'schedule']], ['QUALITY', 'Data Quality', 'Expectations and anomaly detection.', ['expectation', 'check run', 'anomaly']], ['LINEAGE', 'Lineage', 'Tracking where data comes from.', ['dataset', 'column', 'lineage edge']], ['SERVING', 'Serving', 'Exposing curated data to consumers.', ['query', 'materialised view', 'api endpoint']], ['DGOV', 'Data Governance', 'Classification and access control.', ['classification', 'access grant', 'retention rule']], ['RELMGT', 'Release Management', 'Promoting platform versions.', ['release', 'environment', 'rollback plan']]];
  const prev = [];
  FE.forEach(([c, t, d, nouns], i) => {
    g.add(grp('feature', c, t, d)); g.link(c, 'depends_on', 'BUILD'); if (i) g.link(c, 'depends_on', FE[i - 1][0]);
    const bs = addBehaviors(g, r, c, { nouns }, 9, i, prev, { cross: 0.4 }); prev.push(bs);
    for (const b of bs) if (r() < 0.35) g.link(b.id, 'verified_by', pick(r, ['PIPE-GOLDEN', 'PIPE-CONTRACT', 'PIPE-INTEG', 'PIPE-SMOKE', 'PIPE-LOAD']));
  });
  const D = [['STORE', 'Lakehouse On Parquet', 'stack', 'Curated data is stored as partitioned Parquet tables with an open table format.', 'Avoids warehouse lock-in and keeps storage cheap.', ['SERVING']], ['ORCH', 'Airflow For Orchestration', 'stack', 'Pipelines are Airflow DAGs defined in code and deployed with the platform.', 'The team already runs Airflow.', ['ORCH']], ['DBT', 'dbt For Transformations', 'pattern', 'SQL transformations are dbt models with tests; no ad-hoc SQL runs in production.', 'Tests and lineage come for free.', ['QUALITY', 'LINEAGE']], ['REG', 'Schema Registry Contracts', 'interface', 'Producers publish schemas to a registry and consumers pin compatible versions.', 'Breaking changes must surface in CI.', ['QUALITY', 'SERVING']], ['LIN', 'OpenLineage Events', 'interface', 'Jobs emit OpenLineage events to a central collector.', 'Vendor-neutral lineage.', ['LINEAGE']], ['ENV', 'Three Environments', 'architecture', 'The platform runs in dev, staging and production, with identical infrastructure code.', 'Parity reduces surprises at release.', ['RELMGT']], ['CAN', 'Canary Before Promotion', 'pattern', 'Production releases serve 5 percent of traffic for 30 minutes before full promotion.', 'Limits blast radius.', ['RELMGT']], ['MASK', 'Mask PII Outside Production', 'pattern', 'Non-production copies of data are masked with the pinned masking rules.', 'Protects personal data in lower environments.', ['DGOV']]];
  for (const [k, t, cat, st, why, c] of D) { g.add(con('decision', 'DEC-' + k + '-01', t, st, { category: cat, rationale: why })); g.link('DEC-' + k + '-01', 'constrains', ...c); }
  g.link('DEC-CAN-01', 'depends_on', 'DEC-ENV-01'); g.link('PIPE-CANARY', 'depends_on', 'DEC-CAN-01'); g.link('PIPE-IMAGE', 'depends_on', 'DEC-ENV-01');
  const PL = [['SUPPLY-01', 'Signed Images Only', 'hard', 'Only signed container images may be deployed.', ['BUILD', 'RELEASE']], ['EVID-01', 'Evidence Retained', 'hard', 'Every release stores its evidence bundle for two years.', ['RELEASE']], ['FLAKE-01', 'Flaky Test Quarantine', 'soft', 'Tests failing intermittently are quarantined within one working day.', ['BUILD']], ['TIME-01', 'Pipeline Duration Budget', 'soft', 'The pipeline finishes within 45 minutes at the 90th percentile.', ['BUILD', 'RELEASE']], ['PII-01', 'No Raw PII In Logs', 'hard', 'Pipeline logs never contain raw personal data.', ['BUILD', 'RELEASE']], ['FRESH-01', 'Data Freshness', 'soft', 'Curated tables are refreshed within their declared freshness window.', ['SERVING', 'ORCH']], ['ACC-01', 'Access Reviews', 'hard', 'Access grants are reviewed every quarter and unused grants are revoked.', ['DGOV']], ['PIN-01', 'Everything Pinned', 'hard', 'Every external input to a build is pinned by content hash.', ['BUILD']], ['COST-01', 'Budget Alerts', 'soft', 'A monthly budget alert fires at 80 percent of the allocation.', ['RELEASE']], ['DRILL-01', 'Quarterly Drills', 'soft', 'Rollback and restore drills run at least once per quarter.', ['RELMGT']]];
  for (const [k, t, sev, st, c] of PL) { g.add(con('policy', 'POL-' + k, t, st, { severity: sev, verification: [{ kind: 'policy', ruleId: 'POL-' + k }] })); g.link('POL-' + k, 'constrains', ...c); }
  for (const [k, t, st, v, d] of [['REPO', 'Repository Layout', 'The repository has pipelines/, warehouse/, infra/ and ops/ directories.', ['test -d pipelines', 'test -d warehouse', 'test -d infra', 'test -d ops'], 'DEC-ORCH-01'], ['TOOLS', 'Toolchain Manifest', '.tool-versions pins the versions of all build tools.', ['test -f .tool-versions'], 'DEC-DBT-01'], ['MAKE', 'Makefile Entry Points', 'A Makefile exposes one target per pipeline stage.', ['make -n stage-lint'], 'DEC-ENV-01'], ['IAC', 'Infrastructure As Code', 'infra/ contains Terraform modules for each environment.', ['test -d infra/modules', 'terraform -chdir=infra validate'], 'DEC-ENV-01'], ['CI', 'CI Entrypoint', 'A CI workflow invokes the pipeline for every push and tag.', ['test -f .github/workflows/pipeline.yml'], 'DEC-ORCH-01'], ['EVID', 'Evidence Store Bucket', 'An evidence bucket with versioning enabled exists per environment.', ['terraform -chdir=infra output evidence_bucket'], 'DEC-STORE-01']]) { g.add(con('foundation', 'FND-' + k, t, st, { verification: v })); g.link('FND-' + k, 'depends_on', d); }
  g.link('BUILD', 'depends_on', 'FND-REPO', 'FND-TOOLS', 'FND-MAKE'); g.link('RELEASE', 'depends_on', 'BUILD', 'FND-IAC', 'FND-CI');
  return { dir: '07-pipeline-equivalence', title: 'Data Platform Delivery (pipelines, artifacts, equivalence)', description: 'Pinned artifacts, a DAG of pipeline stages derived from them and equivalence contracts verified by stages.', root: 'EQ-SYS-01', g };
}

module.exports = [
  clinic(), designSystem(), pipeline(),
  product({ seed: 8, total: 400, features: 22, cross: 0.35, rich: 0.8, nPol: 12, dir: '08-product-suite', name: 'Product Suite (multi-feature)', descr: 'Large multi-feature SaaS product with all node types and moderate cross-feature coupling.' }),
  product({ seed: 9, total: 1000, features: 40, cross: 2.2, chain: 0.5, rich: 1, extraImpl: 0.15, nPol: 20, dir: '09-dense-stress', name: 'Dense Stress Graph', descr: 'Highly connected stress graph: many cross-feature dependencies and implements edges.' }),
  product({ seed: 10, total: 2500, features: 80, cross: 0.12, chain: 0.1, rich: 0.3, nPol: 16, dir: '10-large-sparse', name: 'Large Sparse Graph', descr: 'Very large mostly-behavior graph with sparse cross-links.' }),
];
