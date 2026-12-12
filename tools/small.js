// Hand-written graphs 01-04.
const { G, grp, beh, con } = require('./lib');

// ---------- 01 todo (behaviors only) ----------
function todo() {
  const g = new G();
  g.add(grp('feature', 'TODO', 'Todo List', 'A single-user todo list: add, complete, edit, delete and filter items.'));
  const rows = [
    ['TODO-01', 'Add Todo Item', 'When the user types a title and presses Enter, a new open item appears at the top of the list.', ['Empty or whitespace-only titles are rejected'], []],
    ['TODO-02', 'Complete Todo Item', 'When the user clicks the checkbox of an open item, the item is marked complete and shown struck through.', ['Completed items remain in the list'], ['TODO-01']],
    ['TODO-03', 'Edit Todo Title', 'When the user double-clicks an item title and confirms with Enter, the item title is updated.', ['Escape discards the edit'], ['TODO-01']],
    ['TODO-04', 'Delete Todo Item', 'When the user clicks the delete icon on an item, the item is removed from the list.', [], ['TODO-01']],
    ['TODO-05', 'Filter By Status', 'When the user selects the Active, Completed or All tab, only items with the matching status are listed.', ['The selected filter survives a page reload'], ['TODO-02']],
  ];
  for (const [id, t, e, c, d] of rows) { g.add(beh(id, t, e, c)); g.link('TODO', 'contains', id); g.link(id, 'depends_on', ...d); }
  return { dir: '01-todo', title: 'Todo List', description: 'Tiny single-feature todo app made of behaviors only.', g };
}

// ---------- 02 auth (~15) ----------
function auth() {
  const g = new G();
  g.add(grp('feature', 'AUTH', 'User Authentication', 'Sign-up, login, session and password recovery for end users.'));
  const rows = [
    ['AUTH-01', 'Sign Up', 'When a visitor submits a unique email and a valid password, the system creates an unverified account and sends a verification email.', ['Passwords must be at least 12 characters'], []],
    ['AUTH-02', 'Verify Email', 'When a user opens the verification link before it expires, the account is marked verified.', ['Verification links expire after 24 hours'], ['AUTH-01']],
    ['AUTH-03', 'Successful Login', 'When a verified user submits valid credentials, the system creates a session and redirects to the dashboard.', ['A secure, HttpOnly session cookie is set before the redirect'], ['AUTH-02']],
    ['AUTH-04', 'Failed Login', 'When a user submits invalid credentials, the system shows a generic error without revealing which field was wrong.', [], ['AUTH-03']],
    ['AUTH-05', 'Account Lockout', 'When five consecutive logins fail within 15 minutes, the account is locked for 15 minutes.', ['A lockout notification email is sent to the account owner'], ['AUTH-04']],
    ['AUTH-06', 'Logout', 'When a logged-in user clicks Log out, the session is destroyed and the user is redirected to the login page.', [], ['AUTH-03']],
    ['AUTH-07', 'Session Expiry', 'When a session has been idle for 30 minutes, the next request is rejected and the user is redirected to login.', [], ['AUTH-03']],
    ['AUTH-08', 'Request Password Reset', 'When a user submits their email on the reset form, the system sends a single-use reset link if the account exists.', ['The response is identical whether or not the account exists'], ['AUTH-02']],
    ['AUTH-09', 'Complete Password Reset', 'When a user submits a new valid password through a reset link, the password is replaced and all existing sessions are revoked.', ['Reset links are single-use'], ['AUTH-08']],
  ];
  for (const [id, t, e, c, d] of rows) { g.add(beh(id, t, e, c)); g.link('AUTH', 'contains', id); g.link(id, 'depends_on', ...d); g.link(id, 'implements', 'DOM-USER-01'); }
  g.add(con('domain', 'DOM-USER-01', 'User Account', 'A user account is identified by a unique, case-insensitively compared email address and carries a verification state and a password hash.', {
    constraints: ['Email uniqueness is enforced by a database unique index', 'An unverified account cannot log in'],
    verification: ['psql -c "\\d users" | grep -q users_email_key'],
  }));
  g.add(con('decision', 'DEC-AUTH-01', 'Bcrypt Password Hashing', 'Passwords are hashed with bcrypt at cost 12.', {
    category: 'stack', verification: ['grep -q bcrypt package.json'], rationale: 'Bcrypt was the default in the chosen web framework when the project started.',
  }));
  g.add(con('decision', 'DEC-AUTH-02', 'Server-Side Sessions', 'Sessions are stored server-side in Redis and referenced by an opaque cookie; no JWTs are issued to browsers.', {
    category: 'pattern', constraints: ['Session ids are 128-bit random values'], verification: ['npm test -- --grep DEC-AUTH-02'],
    rationale: 'Server-side sessions allow immediate revocation on password reset and lockout.',
  }));
  g.add(con('decision', 'DEC-AUTH-03', 'Argon2id Password Hashing', 'Passwords are hashed with argon2id (memory 64 MiB, 3 iterations), replacing bcrypt.', {
    category: 'stack', verification: ['grep -q argon2 package.json'], rationale: 'Argon2id resists GPU cracking better and is the current OWASP first choice.',
  }));
  g.add(con('policy', 'POL-AUTH-RATE-01', 'Auth Endpoint Rate Limiting', 'Every unauthenticated auth endpoint is limited to 20 requests per minute per IP address.', {
    severity: 'hard', constraints: ['Exceeding the limit returns HTTP 429 with a Retry-After header'],
    verification: [{ kind: 'command', command: 'npm run test:ratelimit' }],
  }));
  g.link('DEC-AUTH-03', 'supersedes', 'DEC-AUTH-01');
  g.link('DEC-AUTH-03', 'constrains', 'AUTH-01', 'AUTH-03', 'AUTH-09');
  g.link('DEC-AUTH-01', 'constrains', 'AUTH-01');
  g.link('DEC-AUTH-02', 'constrains', 'AUTH-03', 'AUTH-06', 'AUTH-07');
  g.link('POL-AUTH-RATE-01', 'constrains', 'AUTH');
  g.link('AUTH-03', 'depends_on', 'DEC-AUTH-02');
  return { dir: '02-auth', title: 'User Authentication', description: 'One feature with nine behaviors, a domain concept, decisions with a supersedes link and a rate-limit policy.', g };
}

// ---------- 03 layered web app (~40): Recipe Box ----------
function layered() {
  const g = new G();
  const L = (id, t, d) => g.add(grp('layer', id, t, d));
  const F = (id, t, d) => g.add(grp('feature', id, t, d));
  L('PLATFORM', 'Core Platform', 'Shared runtime, gateway and security baseline.');
  L('DATA', 'Data Layer', 'Persistence and storage conventions shared by all features.');
  L('UI-KIT', 'UI Kit', 'Shared visual language and component conventions.');
  F('ACCOUNTS', 'Accounts', 'Registration, login and profile of cooks.');
  F('RECIPES', 'Recipes', 'Create, organise and view recipes.');
  F('SEARCH', 'Recipe Search', 'Find recipes by text, tag and ingredient.');
  F('SHOPPING', 'Shopping Lists', 'Turn recipes into shopping lists.');
  F('SHARING', 'Sharing', 'Share recipes and collections with other people.');
  const dec = (id, t, cat, st, why, c) => g.add(con('decision', id, t, st, { category: cat, rationale: why, constraints: c, verification: [`npm test -- --grep ${id}`] }));
  dec('DEC-PLAT-01', 'Modular Monolith', 'architecture', 'The backend is a single deployable with one module per feature; modules talk only through exported interfaces.', 'One team, one deploy unit keeps operations cheap while boundaries stay explicit.', ['Cross-module imports outside index files fail lint']);
  dec('DEC-DATA-01', 'SQLite With WAL', 'stack', 'All persistent data lives in a single SQLite database in WAL mode.', 'The expected load is far below SQLite limits and backups become a file copy.', ['Foreign keys are enabled on every connection']);
  dec('DEC-UI-01', 'Server-Rendered HTML Plus Islands', 'interface', 'Pages are server-rendered; interactive widgets hydrate as small islands over JSON endpoints.', 'Recipe pages must be fast on low-end phones in kitchens.', []);
  g.add(con('foundation', 'FND-REPO-01', 'Repository Scaffolding', 'The repository has src/, tests/ and a package.json with lint, test and build scripts.', {
    verification: ['test -d src', 'test -d tests', 'grep -q \'"test"\' package.json'], rationale: 'Agents need a stable layout to place generated code.',
  }));
  g.add(con('foundation', 'FND-DB-01', 'Migration Tooling', 'A migrations/ directory holds ordered SQL files applied by `npm run migrate`.', { verification: ['test -d migrations', 'npm run migrate -- --dry-run'] }));
  g.add(con('policy', 'POL-SEC-01', 'Security Headers Baseline', 'All HTML responses carry CSP, HSTS and frame-ancestors headers.', { severity: 'hard', constraints: ['Violations block release'], verification: [{ kind: 'command', command: 'npm run test:headers' }] }));
  g.add(con('policy', 'POL-PERF-01', 'Recipe Page Budget', 'Recipe pages reach Largest Contentful Paint within 2.5 seconds on a throttled 4G connection.', { severity: 'soft', verification: [{ kind: 'command', command: 'npx lighthouse --preset=perf --assert-lcp=2500 http://localhost:3000/recipes/1' }] }));
  g.add(con('domain', 'DOM-RECIPE-01', 'Recipe', 'A recipe has a title, ordered steps, a list of ingredient lines with quantity and unit, a yield and zero or more tags.', { constraints: ['Quantities are stored as exact fractions, not floats'] }));
  g.add(con('domain', 'DOM-LIST-01', 'Shopping List', 'A shopping list is an ordered set of items, each with a name, aggregated quantity and a checked flag.', { constraints: ['Items with equal name and unit are merged'] }));
  g.add(con('design_token', 'DT-KITCHEN-01', 'Kitchen Palette', 'Primary is warm tomato (#c8452d), surface is cream (#fbf6ee), text is charcoal (#2b2623).', { constraints: ['Text/background contrast is at least 4.5:1'], verification: [{ kind: 'observation', description: 'Contrast checker passes for all palette pairs' }] }));
  g.add(con('api_contract', 'API-RECIPES-01', 'Recipes REST API', 'GET /api/recipes returns a paginated list; POST /api/recipes creates one and returns 201 with the stored recipe.', { constraints: ['Page size defaults to 20 and is capped at 100'], verification: [{ kind: 'http', method: 'GET', url: 'http://localhost:3000/api/recipes', expectStatus: 200 }] }));
  const B = (f, rows) => rows.forEach(([n, t, e, d = []], i) => {
    const id = `${f}-${String(n).padStart(2, '0')}`;
    g.add(beh(id, t, e)); g.link(f, 'contains', id); g.link(id, 'depends_on', ...d.map((x) => (typeof x === 'number' ? `${f}-${String(x).padStart(2, '0')}` : x)));
  });
  B('ACCOUNTS', [[1, 'Register Cook', 'When a visitor submits an email and password, the system creates an account and signs them in.'], [2, 'Log In', 'When a registered cook submits valid credentials, the system starts a session and opens their recipe library.', [1]], [3, 'Edit Profile', 'When a cook saves a new display name or avatar, the profile is updated across all pages.', [2]]]);
  B('RECIPES', [[1, 'Create Recipe', 'When a cook submits the recipe form, the system stores the recipe and opens its page.', ['ACCOUNTS-02']], [2, 'View Recipe', 'When anyone with access opens a recipe, the system shows ingredients and steps in order.', [1]], [3, 'Scale Servings', 'When a cook changes the servings field, all ingredient quantities are rescaled proportionally.', [2]], [4, 'Tag Recipe', 'When a cook adds a tag, the recipe appears in that tag collection.', [1]], [5, 'Attach Photo', 'When a cook uploads a JPEG or PNG, the system stores a resized copy and shows it on the recipe.', [1]], [6, 'Delete Recipe', 'When a cook confirms deletion, the recipe is moved to trash for 30 days.', [1]]]);
  B('SEARCH', [[1, 'Text Search', 'When a cook enters words in the search box, recipes whose title or ingredients match are listed by relevance.', ['RECIPES-01']], [2, 'Filter By Tag', 'When a cook selects a tag, the result list is restricted to recipes with that tag.', [1, 'RECIPES-04']], [3, 'Search By Ingredient', 'When a cook lists ingredients they have, recipes needing only those are listed first.', [1]]]);
  B('SHOPPING', [[1, 'Add Recipe To List', 'When a cook adds a recipe to a shopping list, its ingredients are merged into the list.', ['RECIPES-02']], [2, 'Check Off Item', 'When a cook taps an item, it is marked as bought and moves to the bottom.', [1]], [3, 'Clear Bought Items', 'When a cook selects Clear bought, all checked items are removed from the list.', [2]]]);
  B('SHARING', [[1, 'Create Share Link', 'When a cook enables sharing, the system produces an unguessable read-only link to the recipe.', ['RECIPES-02']], [2, 'Revoke Share Link', 'When a cook disables sharing, the previous link stops working immediately.', [1]], [3, 'Copy Shared Recipe', 'When a signed-in visitor copies a shared recipe, a private copy appears in their library.', [1, 'ACCOUNTS-02']]]);
  // layers contain shared governance nodes
  g.link('PLATFORM', 'contains', 'DEC-PLAT-01', 'POL-SEC-01', 'FND-REPO-01');
  g.link('DATA', 'contains', 'DEC-DATA-01', 'FND-DB-01');
  g.link('UI-KIT', 'contains', 'DEC-UI-01', 'DT-KITCHEN-01');
  g.link('DATA', 'depends_on', 'FND-DB-01', 'FND-REPO-01');
  g.link('PLATFORM', 'depends_on', 'FND-REPO-01');
  g.link('UI-KIT', 'depends_on', 'PLATFORM');
  g.link('FND-DB-01', 'depends_on', 'DEC-DATA-01');
  g.link('FND-REPO-01', 'depends_on', 'DEC-PLAT-01');
  g.link('DEC-PLAT-01', 'constrains', 'PLATFORM');
  g.link('DEC-DATA-01', 'constrains', 'DATA');
  g.link('DEC-UI-01', 'constrains', 'UI-KIT');
  g.link('POL-SEC-01', 'constrains', 'PLATFORM');
  g.link('POL-PERF-01', 'constrains', 'RECIPES');
  for (const f of ['ACCOUNTS', 'RECIPES', 'SEARCH', 'SHOPPING', 'SHARING']) g.link(f, 'depends_on', 'PLATFORM');
  g.link('RECIPES', 'depends_on', 'DATA', 'UI-KIT');
  g.link('SEARCH', 'depends_on', 'RECIPES');
  g.link('SHOPPING', 'depends_on', 'RECIPES');
  g.link('SHARING', 'depends_on', 'RECIPES');
  for (const b of ['RECIPES-01', 'RECIPES-02', 'RECIPES-03']) g.link(b, 'implements', 'DOM-RECIPE-01');
  for (const b of ['SHOPPING-01', 'SHOPPING-02', 'SHOPPING-03']) g.link(b, 'implements', 'DOM-LIST-01');
  g.link('RECIPES-01', 'implements', 'API-RECIPES-01');
  g.link('API-RECIPES-01', 'depends_on', 'DOM-RECIPE-01');
  g.link('DT-KITCHEN-01', 'constrains', 'RECIPES-02');
  g.link('RECIPES-02', 'verified_by', 'POL-PERF-01');
  // multi-level propagation: COOKBOOK > RECIPES > IMPORT > IMPORT-0N; policies on groups reach every descendant
  F('COOKBOOK', 'Cookbook Experience', 'Everything a cook sees around recipes: browsing, searching, shopping and sharing.');
  F('IMPORT', 'Recipe Import', 'Bring recipes in from web pages and files.');
  B('IMPORT', [[1, 'Import From URL', 'When a cook pastes a recipe page URL, the system extracts title, ingredients and steps into a draft recipe.', ['RECIPES-01']], [2, 'Import From File', 'When a cook uploads a recipe file in a supported format, the system creates one draft recipe per entry.', ['RECIPES-01']]]);
  g.link('RECIPES', 'contains', 'IMPORT');
  g.link('COOKBOOK', 'contains', 'RECIPES', 'SEARCH', 'SHOPPING', 'SHARING');
  g.add(con('policy', 'POL-A11Y-01', 'Accessible By Default', 'Every screen in the cookbook experience meets WCAG 2.1 AA and is fully keyboard operable.', { severity: 'hard', constraints: ['Axe reports no serious violations'], verification: [{ kind: 'command', command: 'npx playwright test --grep a11y' }] }));
  g.add(con('policy', 'POL-PRIV-01', 'Private By Default', 'Recipes are visible to their owner only until the owner explicitly shares them.', { severity: 'hard', verification: [{ kind: 'command', command: 'npm run test:privacy' }] }));
  g.link('POL-A11Y-01', 'constrains', 'COOKBOOK');
  g.link('POL-PRIV-01', 'constrains', 'SHARING', 'RECIPES');
  g.link('DT-KITCHEN-01', 'constrains', 'UI-KIT');
  // multi-parent union: IMPORT is contained by RECIPES and SHARING (importing a shared recipe link)
  g.link('SHARING', 'contains', 'IMPORT');
  // layer constrainer attached to a node INSIDE a layer (reaches dependants through the layer closure)
  g.add(con('policy', 'POL-DATA-01', 'Tenant-Scoped Queries', 'Every query against the recipe database is scoped to the owning cook.', { severity: 'hard', verification: [{ kind: 'command', command: 'npm run test:scoping' }] }));
  g.link('POL-DATA-01', 'constrains', 'FND-DB-01');
  g.link('DATA', 'contains', 'POL-DATA-01');
  return { dir: '03-layered-webapp', title: 'Recipe Box (layered web app)', description: 'Layers (platform, data, UI kit) and five features with behaviors, decisions, policies and domain nodes.', g };
}

// ---------- 04 decision-heavy architecture (~60): Ledger platform ----------
function decisions() {
  const g = new G();
  g.add(grp('layer', 'GOVERNANCE', 'Governance', 'Organisation-wide rules every service inherits.'));
  g.add(grp('feature', 'LEDGER', 'Double-Entry Ledger', 'Append-only ledger of balanced journal entries.'));
  g.add(grp('feature', 'INGEST', 'Transaction Ingestion', 'Import of bank and card transactions into the ledger.'));
  g.add(grp('feature', 'REPORTING', 'Financial Reporting', 'Statements and exports derived from the ledger.'));
  // [id, title, category, statement, rationale, constrains[], supersedes[], depends[]]
  const D = [
    ['STORE-01', 'Single PostgreSQL Instance', 'stack', 'The ledger is stored in one PostgreSQL 14 instance with synchronous replication to a standby.', 'The team already operates PostgreSQL and volume is below 50 TPS.', ['LEDGER']],
    ['STORE-02', 'PostgreSQL 16 With Logical Replication', 'stack', 'The ledger is stored in PostgreSQL 16; read models are fed by logical replication.', 'Version 16 enables parallel apply and removes the need for a separate CDC tool.', ['LEDGER', 'REPORTING'], ['STORE-01']],
    ['STORE-03', 'Partition Ledger By Month', 'pattern', 'The journal_entries table is range-partitioned by posting month.', 'Partition pruning keeps month-end queries fast as the table passes a billion rows.', ['LEDGER']],
    ['EVENT-01', 'Events Over Polling', 'pattern', 'Services exchange facts as immutable domain events rather than polling each other.', 'Polling made ingestion latency depend on the slowest consumer.', ['INGEST', 'LEDGER']],
    ['EVENT-02', 'Transactional Outbox', 'pattern', 'Events are written to an outbox table in the same transaction as the state change and relayed to the broker afterwards.', 'Dual writes lost events during broker outages.', ['INGEST', 'LEDGER'], [], ['EVENT-01']],
    ['EVENT-03', 'Kafka As Event Broker', 'stack', 'Kafka is the event broker; one topic per aggregate type, keyed by aggregate id.', 'Per-key ordering is required and Kafka is already offered as a managed service.', ['INGEST', 'LEDGER'], [], ['EVENT-01']],
    ['EVENT-04', 'Redpanda Replaces Kafka', 'stack', 'Redpanda replaces Kafka as the broker while keeping the Kafka wire protocol.', 'Operating ZooKeeper-free brokers halves infrastructure cost.', ['INGEST', 'LEDGER'], ['EVENT-03']],
    ['ARCH-01', 'Service Per Bounded Context', 'architecture', 'Each bounded context (ingestion, ledger, reporting) is a separately deployable service.', 'Teams own contexts end to end and release independently.', ['INGEST', 'LEDGER', 'REPORTING']],
    ['ARCH-02', 'Ledger Writes Through One Service', 'architecture', 'Only the ledger service may write journal entries; other services submit commands.', 'Balance invariants can be enforced in exactly one place.', ['LEDGER'], [], ['ARCH-01']],
    ['ARCH-03', 'CQRS For Reporting', 'architecture', 'Reporting reads from denormalised read models, never from ledger tables.', 'Heavy report queries must not contend with postings.', ['REPORTING'], [], ['ARCH-01', 'ARCH-02']],
    ['API-01', 'REST With JSON:API', 'interface', 'Public APIs are REST using the JSON:API media type.', 'Client teams get consistent pagination and sparse fieldsets for free.', ['LEDGER', 'REPORTING']],
    ['API-02', 'gRPC For Internal Calls', 'interface', 'Service-to-service synchronous calls use gRPC with protobuf contracts stored in a shared repository.', 'Typed contracts catch breaking changes in CI.', ['INGEST', 'LEDGER', 'REPORTING'], [], ['ARCH-01']],
    ['API-03', 'Idempotency Keys On All Writes', 'interface', 'Every mutating endpoint requires an Idempotency-Key header and replays the stored response for repeats.', 'Bank feeds redeliver; double posting is unacceptable.', ['INGEST', 'LEDGER']],
    ['MONEY-01', 'Integer Minor Units', 'pattern', 'Money amounts are stored as 64-bit integers of minor currency units plus an ISO 4217 code.', 'Floating point rounding caused reconciliation breaks in the legacy system.', ['LEDGER', 'INGEST', 'REPORTING']],
    ['MONEY-02', 'Banker Rounding For FX', 'pattern', 'Currency conversion rounds half to even at the final step only.', 'Avoids systematic bias across millions of conversions.', ['LEDGER'], [], ['MONEY-01']],
    ['SEC-01', 'Field-Level Encryption Of Account Numbers', 'architecture', 'Bank account numbers are encrypted per tenant with keys held in a KMS.', 'A database dump must not expose account numbers.', ['INGEST']],
    ['OBS-01', 'OpenTelemetry Everywhere', 'stack', 'All services emit traces, metrics and logs through the OpenTelemetry SDK to a single collector.', 'One instrumentation story for every language in use.', ['INGEST', 'LEDGER', 'REPORTING']],
    ['DEP-01', 'Kubernetes With GitOps', 'architecture', 'Services run on Kubernetes and are deployed only by merging manifests into the environment repository.', 'Auditors can trace every production change to a reviewed commit.', ['INGEST', 'LEDGER', 'REPORTING']],
    ['DEP-02', 'Blue-Green For The Ledger', 'pattern', 'The ledger service is released blue-green with a manual promotion gate.', 'Ledger regressions are costly; rollback must be a traffic switch.', ['LEDGER'], [], ['DEP-01']],
    ['TEN-01', 'Schema Per Tenant', 'architecture', 'Each tenant gets its own PostgreSQL schema; cross-tenant queries are forbidden.', 'Isolation is easier to prove to auditors than row filters.', ['LEDGER', 'REPORTING']],
    ['TEN-02', 'Row-Level Security Per Tenant', 'architecture', 'All tenants share tables; PostgreSQL row-level security enforces tenant isolation.', 'Thousands of schemas made migrations take hours.', ['LEDGER', 'REPORTING'], ['TEN-01']],
    ['CACHE-01', 'No Cache On Balances', 'pattern', 'Account balances are always computed from the ledger or its read model, never cached in application memory.', 'Stale balances caused customer-visible errors.', ['LEDGER', 'REPORTING']],
    ['QUEUE-01', 'Dead Letter Queues', 'pattern', 'Every consumer has a dead-letter topic and an alert on its depth.', 'Poison messages must not block ingestion.', ['INGEST'], [], ['EVENT-03']],
    ['QUEUE-02', 'Retry With Backoff', 'pattern', 'Consumers retry transient failures with exponential backoff up to five attempts before dead-lettering.', 'Immediate retries amplified outages.', ['INGEST'], [], ['QUEUE-01']],
    ['AUTHN-01', 'OIDC For Users', 'interface', 'Users authenticate through OpenID Connect against the corporate identity provider.', 'Single sign-on and central offboarding.', ['LEDGER', 'REPORTING']],
    ['AUTHZ-01', 'Role-Based Access With Four-Eyes On Reversals', 'architecture', 'Permissions are role-based; reversing an entry needs a second approver.', 'Segregation of duties is an audit requirement.', ['LEDGER']],
    ['FMT-01', 'ISO 20022 Import Format', 'interface', 'Bank statements are imported in ISO 20022 CAMT formats; proprietary formats are converted upstream.', 'One parser instead of one per bank.', ['INGEST']],
    ['AUD-01', 'Immutable Audit Log', 'pattern', 'Every command and its outcome is appended to a write-once audit store with hash chaining.', 'Regulators require tamper evidence.', ['LEDGER', 'INGEST']],
  ];
  for (const [k, t, cat, st, why, cons, sup = [], dep = []] of D) {
    const id = 'DEC-' + k;
    g.add(con('decision', id, t, st, { category: cat, rationale: why, verification: [`npm test -- --grep ${id}`], metadata: undefined }));
    g.link(id, 'constrains', ...cons);
    g.link(id, 'supersedes', ...sup.map((s) => 'DEC-' + s));
    g.link(id, 'depends_on', ...dep.map((s) => 'DEC-' + s));
  }
  // alternatives recorded on a few decisions
  g.get('DEC-EVENT-03').metadata.rejected_alternatives = [{ title: 'RabbitMQ', reason: 'No per-key ordering guarantee across consumers without sharding.' }];
  g.get('DEC-ARCH-01').metadata.rejected_alternatives = [{ title: 'Modular monolith', reason: 'Release coupling blocked the ingestion team from shipping weekly.' }];
  const P = [
    ['PCI-01', 'No Card Numbers At Rest', 'hard', 'Primary account numbers must never be persisted in any store.', ['INGEST']],
    ['RET-01', 'Seven-Year Retention', 'hard', 'Ledger and audit data are retained for seven years and then purged by a reviewed job.', ['LEDGER']],
    ['SLO-01', 'Posting Latency Objective', 'soft', 'The 99th percentile latency of POST /journal-entries is below 300 ms over 30 days.', ['LEDGER']],
    ['SLO-02', 'Report Freshness', 'soft', 'Reporting read models lag the ledger by less than 60 seconds at the 95th percentile.', ['REPORTING']],
    ['DEP-01', 'Pinned Dependencies', 'hard', 'All dependencies are locked to exact versions with checksums.', []],
    ['LOG-01', 'No Secrets In Logs', 'hard', 'Logs and traces must not contain credentials, account numbers or tokens.', []],
  ];
  for (const [k, t, sev, st, c] of P) { const id = 'POL-' + k; g.add(con('policy', id, t, st, { severity: sev, verification: [{ kind: 'policy', ruleId: id }] })); g.link(id, 'constrains', ...c); }
  g.link('POL-DEP-01', 'constrains', 'GOVERNANCE'); g.link('POL-LOG-01', 'constrains', 'GOVERNANCE');
  g.link('GOVERNANCE', 'contains', 'POL-DEP-01', 'POL-LOG-01', 'FND-GOV-01');
  const F = [['GOV-01', 'Monorepo Layout', 'The repository has services/, proto/ and deploy/ directories.', ['test -d services', 'test -d proto', 'test -d deploy'], ['DEC-ARCH-01']],
    ['GOV-02', 'Protobuf Toolchain', 'buf is configured with a buf.yaml at proto/.', ['test -f proto/buf.yaml', 'buf lint proto'], ['DEC-API-02']],
    ['GOV-03', 'Local Stack', 'docker-compose.yml starts PostgreSQL and the broker for local development.', ['test -f docker-compose.yml', 'docker compose config -q'], ['DEC-STORE-02', 'DEC-EVENT-04']]];
  for (const [k, t, st, v, d] of F) { const id = 'FND-' + k; g.add(con('foundation', id, t, st, { verification: v, rationale: undefined })); g.link(id, 'depends_on', ...d); }
  g.link('GOVERNANCE', 'depends_on', 'FND-GOV-02');
  const DOM = [['ACCT-01', 'Ledger Account', 'An account has a code, a currency, a normal balance side and an optional parent account.'], ['JE-01', 'Journal Entry', 'A journal entry is an immutable set of two or more lines whose debits equal credits per currency.'], ['TXN-01', 'External Transaction', 'An external transaction is a bank or card movement identified by source and source-assigned id.']];
  for (const [k, t, st] of DOM) g.add(con('domain', 'DOM-' + k, t, st));
  const B = (f, rows) => rows.forEach(([n, t, e, imp, d = []], i) => {
    const id = `${f}-${String(n).padStart(2, '0')}`;
    g.add(beh(id, t, e)); g.link(f, 'contains', id); g.link(id, 'implements', ...(imp || [])); g.link(id, 'depends_on', ...d.map((x) => (typeof x === 'number' ? `${f}-${String(x).padStart(2, '0')}` : x)));
  });
  B('LEDGER', [[1, 'Post Balanced Entry', 'When a command to post an entry with balanced lines is received, the entry is stored and an EntryPosted event is emitted.', ['DOM-JE-01']], [2, 'Reject Unbalanced Entry', 'When posted lines do not balance per currency, the command is rejected with a 422 and nothing is stored.', ['DOM-JE-01'], [1]], [3, 'Reverse Entry', 'When an authorised user reverses an entry, a mirror entry with swapped sides is posted and linked to the original.', ['DOM-JE-01'], [1]], [4, 'Open Account', 'When an administrator creates an account with a unique code, it becomes available for postings.', ['DOM-ACCT-01']], [5, 'Close Period', 'When a period is closed, postings dated inside it are rejected.', [], [1]]]);
  B('INGEST', [[1, 'Import Bank File', 'When a CAMT.053 file is uploaded, each statement line becomes an external transaction.', ['DOM-TXN-01']], [2, 'Deduplicate Transactions', 'When a transaction with an already-seen source id arrives, it is ignored and counted as a duplicate.', ['DOM-TXN-01'], [1]], [3, 'Map To Ledger Account', 'When a transaction matches a mapping rule, a posting command for the mapped account is issued.', ['DOM-TXN-01'], [2, 'LEDGER-01']], [4, 'Quarantine Unmapped', 'When no rule matches a transaction, it is placed in the review queue with its raw payload.', [], [2]]]);
  B('REPORTING', [[1, 'Trial Balance', 'When a user requests a trial balance for a date, the report lists each account balance and the totals match.', ['DOM-ACCT-01'], ['LEDGER-01']], [2, 'Income Statement', 'When a user requests an income statement for a period, revenue and expense accounts are summarised.', ['DOM-ACCT-01'], [1]], [3, 'Export To CSV', 'When a user exports any report, a CSV with the same figures is downloaded.', [], [1]]]);
  g.link('LEDGER', 'depends_on', 'GOVERNANCE'); g.link('INGEST', 'depends_on', 'GOVERNANCE', 'LEDGER'); g.link('REPORTING', 'depends_on', 'GOVERNANCE', 'LEDGER');
  g.link('POL-PCI-01', 'verified_by', 'DEC-SEC-01');
  // multi-level propagation: LEDGER-PLATFORM > REPORTING > REPORT-EXPORT > REPORT-EXPORT-0N
  g.add(grp('feature', 'LEDGER-PLATFORM', 'Ledger Platform', 'The whole financial system: ledger, ingestion and reporting.'));
  g.add(grp('feature', 'REPORT-EXPORT', 'Report Export', 'Delivering reports as files to auditors and tax advisors.'));
  B('REPORT-EXPORT', [[1, 'Export Report As CSV', 'When a user exports a report as CSV, the file lists the same rows and totals as the on-screen report.', ['DOM-ACCT-01'], ['REPORTING-01']], [2, 'Export Signed PDF', 'When an auditor requests a signed PDF, the system renders the report and attaches a detached signature.', ['DOM-ACCT-01'], ['REPORT-EXPORT-01']]]);
  g.link('REPORTING', 'contains', 'REPORT-EXPORT');
  g.link('LEDGER-PLATFORM', 'contains', 'LEDGER', 'INGEST', 'REPORTING');
  g.add(con('policy', 'POL-SOX-01', 'Segregation Of Duties', 'No single user may both create and approve the same financial record or export.', { severity: 'hard', constraints: ['Approval attempts by the creator are rejected and audited'], verification: [{ kind: 'policy', ruleId: 'POL-SOX-01' }] }));
  g.link('POL-SOX-01', 'constrains', 'LEDGER-PLATFORM');
  // multi-parent union: a second parent for REPORT-EXPORT-02 (signed PDFs are also a ledger concern)
  g.link('LEDGER', 'contains', 'REPORT-EXPORT-02');
  // layer propagation with supersedes pruning: POL-LOG-02 replaces POL-LOG-01 for everything that depends on GOVERNANCE
  g.add(con('policy', 'POL-LOG-02', 'Structured Logs Only', 'Services emit structured JSON logs with a correlation id and no secrets.', { severity: 'hard', verification: [{ kind: 'policy', ruleId: 'POL-LOG-02' }] }));
  g.link('POL-LOG-02', 'constrains', 'GOVERNANCE'); g.link('POL-LOG-02', 'supersedes', 'POL-LOG-01'); g.link('GOVERNANCE', 'contains', 'POL-LOG-02');
  return { dir: '04-decision-heavy', title: 'Ledger Platform Architecture', description: 'Decision-dense architecture graph: supersedes chains, categories, policies, foundations and few behaviors.', g };
}
module.exports = [todo(), auth(), layered(), decisions()];
