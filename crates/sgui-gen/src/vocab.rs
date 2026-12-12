//! Vocabulary (product areas, behavior templates) and the static row tables of all graphs, ported from tools/*.js.

#![allow(clippy::type_complexity)]
pub struct Area {
    pub code: &'static str,
    pub name: &'static str,
    pub nouns: &'static [&'static str],
}

pub const AREAS: &[Area] = &[
    Area {
        code: "ACCOUNTS",
        name: "Accounts",
        nouns: &["account", "profile", "preference"],
    },
    Area {
        code: "BILLING",
        name: "Billing",
        nouns: &["invoice", "payment method", "subscription", "refund"],
    },
    Area {
        code: "CATALOG",
        name: "Catalog",
        nouns: &["product", "category", "variant", "price list"],
    },
    Area {
        code: "CART",
        name: "Shopping Cart",
        nouns: &["cart item", "coupon", "saved cart"],
    },
    Area {
        code: "CHECKOUT",
        name: "Checkout",
        nouns: &["order", "shipping address", "tax quote"],
    },
    Area {
        code: "ORDERS",
        name: "Order Management",
        nouns: &["order", "return", "shipment"],
    },
    Area {
        code: "INVENTORY",
        name: "Inventory",
        nouns: &["stock item", "warehouse", "stock transfer"],
    },
    Area {
        code: "SEARCH",
        name: "Search",
        nouns: &["saved search", "search index", "suggestion"],
    },
    Area {
        code: "NOTIFY",
        name: "Notifications",
        nouns: &["notification", "template", "channel"],
    },
    Area {
        code: "MESSAGING",
        name: "Messaging",
        nouns: &["message", "thread", "attachment"],
    },
    Area {
        code: "PROJECTS",
        name: "Projects",
        nouns: &["project", "milestone", "board"],
    },
    Area {
        code: "TASKS",
        name: "Tasks",
        nouns: &["task", "label", "checklist item"],
    },
    Area {
        code: "CALENDAR",
        name: "Calendar",
        nouns: &["event", "reminder", "availability slot"],
    },
    Area {
        code: "DOCS",
        name: "Documents",
        nouns: &["document", "revision", "folder"],
    },
    Area {
        code: "FILES",
        name: "File Storage",
        nouns: &["file", "upload", "share link"],
    },
    Area {
        code: "REPORTS",
        name: "Reports",
        nouns: &["report", "dashboard", "scheduled report"],
    },
    Area {
        code: "ANALYTICS",
        name: "Analytics",
        nouns: &["metric", "funnel", "cohort"],
    },
    Area {
        code: "ADMIN",
        name: "Administration",
        nouns: &["user role", "feature flag", "audit entry"],
    },
    Area {
        code: "TEAMS",
        name: "Teams",
        nouns: &["team", "invitation", "membership"],
    },
    Area {
        code: "IDENTITY",
        name: "Identity",
        nouns: &["identity provider", "session", "api key"],
    },
    Area {
        code: "WEBHOOKS",
        name: "Webhooks",
        nouns: &["webhook endpoint", "delivery", "event type"],
    },
    Area {
        code: "CONNECT",
        name: "Integrations",
        nouns: &["connector", "sync job", "field mapping"],
    },
    Area {
        code: "SUPPORT",
        name: "Support Desk",
        nouns: &["ticket", "macro", "satisfaction survey"],
    },
    Area {
        code: "HELP",
        name: "Knowledge Base",
        nouns: &["article", "collection", "feedback entry"],
    },
    Area {
        code: "CRM",
        name: "Customer Relations",
        nouns: &["contact", "deal", "pipeline stage"],
    },
    Area {
        code: "PEOPLE",
        name: "People",
        nouns: &["employee", "leave request", "timesheet"],
    },
    Area {
        code: "PAYROLL",
        name: "Payroll",
        nouns: &["pay run", "pay slip", "deduction"],
    },
    Area {
        code: "EXPENSES",
        name: "Expenses",
        nouns: &["expense", "receipt", "approval"],
    },
    Area {
        code: "FINANCE",
        name: "Finance",
        nouns: &["journal entry", "account code", "reconciliation"],
    },
    Area {
        code: "BOOKING",
        name: "Booking",
        nouns: &["reservation", "resource", "waitlist entry"],
    },
    Area {
        code: "MEDIA",
        name: "Media Library",
        nouns: &["image", "album", "transcode job"],
    },
    Area {
        code: "COMMENTS",
        name: "Comments",
        nouns: &["comment", "reaction", "mention"],
    },
    Area {
        code: "MODERATE",
        name: "Moderation",
        nouns: &["report", "case", "ban"],
    },
    Area {
        code: "LOYALTY",
        name: "Loyalty",
        nouns: &["reward", "points balance", "tier"],
    },
    Area {
        code: "SHIPPING",
        name: "Shipping",
        nouns: &["carrier", "label", "tracking event"],
    },
    Area {
        code: "DEVICES",
        name: "Devices",
        nouns: &["device", "firmware release", "telemetry stream"],
    },
    Area {
        code: "ALERTS",
        name: "Alerting",
        nouns: &["alert rule", "incident", "on-call schedule"],
    },
    Area {
        code: "BACKUP",
        name: "Backup",
        nouns: &["snapshot", "restore job", "retention rule"],
    },
    Area {
        code: "LOCALE",
        name: "Localisation",
        nouns: &["translation", "locale", "currency rate"],
    },
    Area {
        code: "ONBOARD",
        name: "Onboarding",
        nouns: &["checklist", "tour step", "sample dataset"],
    },
];

pub const TPL: &[(&str, &str)] = &[
    (
        "Create {N}",
        "When a user submits the new {n} form with valid data, the system stores the {n} and shows it in the list.",
    ),
    (
        "View {N} Details",
        "When a user opens the {n}, the system displays its full details within 300 ms.",
    ),
    (
        "Edit {N}",
        "When a user saves changes to the {n}, the system validates the input and updates the stored {n}.",
    ),
    (
        "Delete {N}",
        "When a user confirms deletion of the {n}, the system removes it and records an audit entry.",
    ),
    (
        "Search {N}",
        "When a user types in the {n} search box, the system lists matching results ordered by relevance.",
    ),
    (
        "Filter {N} List",
        "When a user applies a filter to the {n} list, only matching entries remain visible.",
    ),
    (
        "Sort {N} List",
        "When a user clicks a column header in the {n} list, the entries are reordered by that column.",
    ),
    (
        "Paginate {N} List",
        "When a user scrolls to the end of the {n} list, the next page of 25 entries is loaded.",
    ),
    (
        "Export {N} Data",
        "When a user requests an export of {n} data, the system produces a CSV file for download.",
    ),
    (
        "Import {N} Data",
        "When a user uploads a CSV of {n} records, valid rows are stored and invalid rows are reported.",
    ),
    (
        "Archive {N}",
        "When a user archives the {n}, it disappears from default views but stays retrievable.",
    ),
    (
        "Restore {N}",
        "When a user restores an archived {n}, it reappears in default views with its history intact.",
    ),
    (
        "Duplicate {N}",
        "When a user duplicates the {n}, the system creates an independent copy named with a Copy suffix.",
    ),
    (
        "Share {N}",
        "When a user shares the {n} with a colleague, the colleague can open it from their own list.",
    ),
    (
        "Comment On {N}",
        "When a user posts a comment on the {n}, it is appended to the discussion and visible to collaborators.",
    ),
    (
        "Bulk Update {N}",
        "When a user selects several {n} entries and applies a change, all selected entries are updated together.",
    ),
    (
        "Tag {N}",
        "When a user adds a tag to the {n}, the {n} appears under that tag in the tag filter.",
    ),
    (
        "Watch {N}",
        "When a user watches the {n}, they are notified about every later change to it.",
    ),
    (
        "Notify On {N} Change",
        "When the {n} changes, each subscriber receives a notification within one minute.",
    ),
    (
        "Validate {N} Input",
        "When the {n} form is submitted with invalid fields, the system highlights each field and explains the error.",
    ),
    (
        "Audit {N} History",
        "When an administrator opens the {n} history, every change is listed with author and timestamp.",
    ),
    (
        "Authorise {N} Changes",
        "When a user without the required role modifies the {n}, the system rejects the request with 403.",
    ),
    (
        "Rate Limit {N} Writes",
        "When a client exceeds 60 {n} writes per minute, further writes are rejected with 429.",
    ),
    (
        "Cache {N} Lookups",
        "When the {n} is requested repeatedly, the system serves it from cache until it changes.",
    ),
    (
        "Reorder {N}",
        "When a user drags the {n} to a new position, the new order is saved and persists after reload.",
    ),
    (
        "Merge {N}",
        "When a user merges two {n} entries, references to both are redirected to the surviving entry.",
    ),
];

pub const TODO_ROWS: &[(&str, &str, &str, &[&str], &[&str])] = &[
    (
        "TODO-01",
        "Add Todo Item",
        "When the user types a title and presses Enter, a new open item appears at the top of the list.",
        &["Empty or whitespace-only titles are rejected"],
        &[],
    ),
    (
        "TODO-02",
        "Complete Todo Item",
        "When the user clicks the checkbox of an open item, the item is marked complete and shown struck through.",
        &["Completed items remain in the list"],
        &["TODO-01"],
    ),
    (
        "TODO-03",
        "Edit Todo Title",
        "When the user double-clicks an item title and confirms with Enter, the item title is updated.",
        &["Escape discards the edit"],
        &["TODO-01"],
    ),
    (
        "TODO-04",
        "Delete Todo Item",
        "When the user clicks the delete icon on an item, the item is removed from the list.",
        &[],
        &["TODO-01"],
    ),
    (
        "TODO-05",
        "Filter By Status",
        "When the user selects the Active, Completed or All tab, only items with the matching status are listed.",
        &["The selected filter survives a page reload"],
        &["TODO-02"],
    ),
];

pub const AUTH_ROWS: &[(&str, &str, &str, &[&str], &[&str])] = &[
    ("AUTH-01", "Sign Up", "When a visitor submits a unique email and a valid password, the system creates an unverified account and sends a verification email.", &["Passwords must be at least 12 characters"], &[]),
    ("AUTH-02", "Verify Email", "When a user opens the verification link before it expires, the account is marked verified.", &["Verification links expire after 24 hours"], &["AUTH-01"]),
    ("AUTH-03", "Successful Login", "When a verified user submits valid credentials, the system creates a session and redirects to the dashboard.", &["A secure, HttpOnly session cookie is set before the redirect"], &["AUTH-02"]),
    ("AUTH-04", "Failed Login", "When a user submits invalid credentials, the system shows a generic error without revealing which field was wrong.", &[], &["AUTH-03"]),
    ("AUTH-05", "Account Lockout", "When five consecutive logins fail within 15 minutes, the account is locked for 15 minutes.", &["A lockout notification email is sent to the account owner"], &["AUTH-04"]),
    ("AUTH-06", "Logout", "When a logged-in user clicks Log out, the session is destroyed and the user is redirected to the login page.", &[], &["AUTH-03"]),
    ("AUTH-07", "Session Expiry", "When a session has been idle for 30 minutes, the next request is rejected and the user is redirected to login.", &[], &["AUTH-03"]),
    ("AUTH-08", "Request Password Reset", "When a user submits their email on the reset form, the system sends a single-use reset link if the account exists.", &["The response is identical whether or not the account exists"], &["AUTH-02"]),
    ("AUTH-09", "Complete Password Reset", "When a user submits a new valid password through a reset link, the password is replaced and all existing sessions are revoked.", &["Reset links are single-use"], &["AUTH-08"]),
];

pub const L3_ACCOUNTS: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Register Cook",
        "When a visitor submits an email and password, the system creates an account and signs them in.",
        &[],
        &[],
    ),
    (
        2,
        "Log In",
        "When a registered cook submits valid credentials, the system starts a session and opens their recipe library.",
        &[],
        &["ACCOUNTS-01"],
    ),
    (
        3,
        "Edit Profile",
        "When a cook saves a new display name or avatar, the profile is updated across all pages.",
        &[],
        &["ACCOUNTS-02"],
    ),
];

pub const L3_RECIPES: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Create Recipe",
        "When a cook submits the recipe form, the system stores the recipe and opens its page.",
        &[],
        &["ACCOUNTS-02"],
    ),
    (
        2,
        "View Recipe",
        "When anyone with access opens a recipe, the system shows ingredients and steps in order.",
        &[],
        &["RECIPES-01"],
    ),
    (
        3,
        "Scale Servings",
        "When a cook changes the servings field, all ingredient quantities are rescaled proportionally.",
        &[],
        &["RECIPES-02"],
    ),
    (
        4,
        "Tag Recipe",
        "When a cook adds a tag, the recipe appears in that tag collection.",
        &[],
        &["RECIPES-01"],
    ),
    (
        5,
        "Attach Photo",
        "When a cook uploads a JPEG or PNG, the system stores a resized copy and shows it on the recipe.",
        &[],
        &["RECIPES-01"],
    ),
    (
        6,
        "Delete Recipe",
        "When a cook confirms deletion, the recipe is moved to trash for 30 days.",
        &[],
        &["RECIPES-01"],
    ),
];

pub const L3_SEARCH: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Text Search",
        "When a cook enters words in the search box, recipes whose title or ingredients match are listed by relevance.",
        &[],
        &["RECIPES-01"],
    ),
    (
        2,
        "Filter By Tag",
        "When a cook selects a tag, the result list is restricted to recipes with that tag.",
        &[],
        &["SEARCH-01", "RECIPES-04"],
    ),
    (
        3,
        "Search By Ingredient",
        "When a cook lists ingredients they have, recipes needing only those are listed first.",
        &[],
        &["SEARCH-01"],
    ),
];

pub const L3_SHOPPING: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Add Recipe To List",
        "When a cook adds a recipe to a shopping list, its ingredients are merged into the list.",
        &[],
        &["RECIPES-02"],
    ),
    (
        2,
        "Check Off Item",
        "When a cook taps an item, it is marked as bought and moves to the bottom.",
        &[],
        &["SHOPPING-01"],
    ),
    (
        3,
        "Clear Bought Items",
        "When a cook selects Clear bought, all checked items are removed from the list.",
        &[],
        &["SHOPPING-02"],
    ),
];

pub const L3_SHARING: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Create Share Link",
        "When a cook enables sharing, the system produces an unguessable read-only link to the recipe.",
        &[],
        &["RECIPES-02"],
    ),
    (
        2,
        "Revoke Share Link",
        "When a cook disables sharing, the previous link stops working immediately.",
        &[],
        &["SHARING-01"],
    ),
    (
        3,
        "Copy Shared Recipe",
        "When a signed-in visitor copies a shared recipe, a private copy appears in their library.",
        &[],
        &["SHARING-01", "ACCOUNTS-02"],
    ),
];

pub const L3_IMPORT: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Import From URL",
        "When a cook pastes a recipe page URL, the system extracts title, ingredients and steps into a draft recipe.",
        &[],
        &["RECIPES-01"],
    ),
    (
        2,
        "Import From File",
        "When a cook uploads a recipe file in a supported format, the system creates one draft recipe per entry.",
        &[],
        &["RECIPES-01"],
    ),
];

pub const L4_LEDGER: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (1, "Post Balanced Entry", "When a command to post an entry with balanced lines is received, the entry is stored and an EntryPosted event is emitted.", &["DOM-JE-01"], &[]),
    (2, "Reject Unbalanced Entry", "When posted lines do not balance per currency, the command is rejected with a 422 and nothing is stored.", &["DOM-JE-01"], &["LEDGER-01"]),
    (3, "Reverse Entry", "When an authorised user reverses an entry, a mirror entry with swapped sides is posted and linked to the original.", &["DOM-JE-01"], &["LEDGER-01"]),
    (4, "Open Account", "When an administrator creates an account with a unique code, it becomes available for postings.", &["DOM-ACCT-01"], &[]),
    (5, "Close Period", "When a period is closed, postings dated inside it are rejected.", &[], &["LEDGER-01"]),
];

pub const L4_INGEST: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Import Bank File",
        "When a CAMT.053 file is uploaded, each statement line becomes an external transaction.",
        &["DOM-TXN-01"],
        &[],
    ),
    (
        2,
        "Deduplicate Transactions",
        "When a transaction with an already-seen source id arrives, it is ignored and counted as a duplicate.",
        &["DOM-TXN-01"],
        &["INGEST-01"],
    ),
    (
        3,
        "Map To Ledger Account",
        "When a transaction matches a mapping rule, a posting command for the mapped account is issued.",
        &["DOM-TXN-01"],
        &["INGEST-02", "LEDGER-01"],
    ),
    (
        4,
        "Quarantine Unmapped",
        "When no rule matches a transaction, it is placed in the review queue with its raw payload.",
        &[],
        &["INGEST-02"],
    ),
];

pub const L4_REPORTING: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Trial Balance",
        "When a user requests a trial balance for a date, the report lists each account balance and the totals match.",
        &["DOM-ACCT-01"],
        &["LEDGER-01"],
    ),
    (
        2,
        "Income Statement",
        "When a user requests an income statement for a period, revenue and expense accounts are summarised.",
        &["DOM-ACCT-01"],
        &["REPORTING-01"],
    ),
    (
        3,
        "Export To CSV",
        "When a user exports any report, a CSV with the same figures is downloaded.",
        &[],
        &["REPORTING-01"],
    ),
];

pub const L4_REPORT_EXPORT: &[(usize, &str, &str, &[&str], &[&str])] = &[
    (
        1,
        "Export Report As CSV",
        "When a user exports a report as CSV, the file lists the same rows and totals as the on-screen report.",
        &["DOM-ACCT-01"],
        &["REPORTING-01"],
    ),
    (
        2,
        "Export Signed PDF",
        "When an auditor requests a signed PDF, the system renders the report and attaches a detached signature.",
        &["DOM-ACCT-01"],
        &["REPORT-EXPORT-01"],
    ),
];

pub const DEC4: &[(&str, &str, &str, &str, &str, &[&str], &[&str], &[&str])] = &[
    ("STORE-01", "Single PostgreSQL Instance", "stack", "The ledger is stored in one PostgreSQL 14 instance with synchronous replication to a standby.", "The team already operates PostgreSQL and volume is below 50 TPS.", &["LEDGER"], &[], &[]),
    ("STORE-02", "PostgreSQL 16 With Logical Replication", "stack", "The ledger is stored in PostgreSQL 16; read models are fed by logical replication.", "Version 16 enables parallel apply and removes the need for a separate CDC tool.", &["LEDGER", "REPORTING"], &["STORE-01"], &[]),
    ("STORE-03", "Partition Ledger By Month", "pattern", "The journal_entries table is range-partitioned by posting month.", "Partition pruning keeps month-end queries fast as the table passes a billion rows.", &["LEDGER"], &[], &[]),
    ("EVENT-01", "Events Over Polling", "pattern", "Services exchange facts as immutable domain events rather than polling each other.", "Polling made ingestion latency depend on the slowest consumer.", &["INGEST", "LEDGER"], &[], &[]),
    ("EVENT-02", "Transactional Outbox", "pattern", "Events are written to an outbox table in the same transaction as the state change and relayed to the broker afterwards.", "Dual writes lost events during broker outages.", &["INGEST", "LEDGER"], &[], &["EVENT-01"]),
    ("EVENT-03", "Kafka As Event Broker", "stack", "Kafka is the event broker; one topic per aggregate type, keyed by aggregate id.", "Per-key ordering is required and Kafka is already offered as a managed service.", &["INGEST", "LEDGER"], &[], &["EVENT-01"]),
    ("EVENT-04", "Redpanda Replaces Kafka", "stack", "Redpanda replaces Kafka as the broker while keeping the Kafka wire protocol.", "Operating ZooKeeper-free brokers halves infrastructure cost.", &["INGEST", "LEDGER"], &["EVENT-03"], &[]),
    ("ARCH-01", "Service Per Bounded Context", "architecture", "Each bounded context (ingestion, ledger, reporting) is a separately deployable service.", "Teams own contexts end to end and release independently.", &["INGEST", "LEDGER", "REPORTING"], &[], &[]),
    ("ARCH-02", "Ledger Writes Through One Service", "architecture", "Only the ledger service may write journal entries; other services submit commands.", "Balance invariants can be enforced in exactly one place.", &["LEDGER"], &[], &["ARCH-01"]),
    ("ARCH-03", "CQRS For Reporting", "architecture", "Reporting reads from denormalised read models, never from ledger tables.", "Heavy report queries must not contend with postings.", &["REPORTING"], &[], &["ARCH-01", "ARCH-02"]),
    ("API-01", "REST With JSON:API", "interface", "Public APIs are REST using the JSON:API media type.", "Client teams get consistent pagination and sparse fieldsets for free.", &["LEDGER", "REPORTING"], &[], &[]),
    ("API-02", "gRPC For Internal Calls", "interface", "Service-to-service synchronous calls use gRPC with protobuf contracts stored in a shared repository.", "Typed contracts catch breaking changes in CI.", &["INGEST", "LEDGER", "REPORTING"], &[], &["ARCH-01"]),
    ("API-03", "Idempotency Keys On All Writes", "interface", "Every mutating endpoint requires an Idempotency-Key header and replays the stored response for repeats.", "Bank feeds redeliver; double posting is unacceptable.", &["INGEST", "LEDGER"], &[], &[]),
    ("MONEY-01", "Integer Minor Units", "pattern", "Money amounts are stored as 64-bit integers of minor currency units plus an ISO 4217 code.", "Floating point rounding caused reconciliation breaks in the legacy system.", &["LEDGER", "INGEST", "REPORTING"], &[], &[]),
    ("MONEY-02", "Banker Rounding For FX", "pattern", "Currency conversion rounds half to even at the final step only.", "Avoids systematic bias across millions of conversions.", &["LEDGER"], &[], &["MONEY-01"]),
    ("SEC-01", "Field-Level Encryption Of Account Numbers", "architecture", "Bank account numbers are encrypted per tenant with keys held in a KMS.", "A database dump must not expose account numbers.", &["INGEST"], &[], &[]),
    ("OBS-01", "OpenTelemetry Everywhere", "stack", "All services emit traces, metrics and logs through the OpenTelemetry SDK to a single collector.", "One instrumentation story for every language in use.", &["INGEST", "LEDGER", "REPORTING"], &[], &[]),
    ("DEP-01", "Kubernetes With GitOps", "architecture", "Services run on Kubernetes and are deployed only by merging manifests into the environment repository.", "Auditors can trace every production change to a reviewed commit.", &["INGEST", "LEDGER", "REPORTING"], &[], &[]),
    ("DEP-02", "Blue-Green For The Ledger", "pattern", "The ledger service is released blue-green with a manual promotion gate.", "Ledger regressions are costly; rollback must be a traffic switch.", &["LEDGER"], &[], &["DEP-01"]),
    ("TEN-01", "Schema Per Tenant", "architecture", "Each tenant gets its own PostgreSQL schema; cross-tenant queries are forbidden.", "Isolation is easier to prove to auditors than row filters.", &["LEDGER", "REPORTING"], &[], &[]),
    ("TEN-02", "Row-Level Security Per Tenant", "architecture", "All tenants share tables; PostgreSQL row-level security enforces tenant isolation.", "Thousands of schemas made migrations take hours.", &["LEDGER", "REPORTING"], &["TEN-01"], &[]),
    ("CACHE-01", "No Cache On Balances", "pattern", "Account balances are always computed from the ledger or its read model, never cached in application memory.", "Stale balances caused customer-visible errors.", &["LEDGER", "REPORTING"], &[], &[]),
    ("QUEUE-01", "Dead Letter Queues", "pattern", "Every consumer has a dead-letter topic and an alert on its depth.", "Poison messages must not block ingestion.", &["INGEST"], &[], &["EVENT-03"]),
    ("QUEUE-02", "Retry With Backoff", "pattern", "Consumers retry transient failures with exponential backoff up to five attempts before dead-lettering.", "Immediate retries amplified outages.", &["INGEST"], &[], &["QUEUE-01"]),
    ("AUTHN-01", "OIDC For Users", "interface", "Users authenticate through OpenID Connect against the corporate identity provider.", "Single sign-on and central offboarding.", &["LEDGER", "REPORTING"], &[], &[]),
    ("AUTHZ-01", "Role-Based Access With Four-Eyes On Reversals", "architecture", "Permissions are role-based; reversing an entry needs a second approver.", "Segregation of duties is an audit requirement.", &["LEDGER"], &[], &[]),
    ("FMT-01", "ISO 20022 Import Format", "interface", "Bank statements are imported in ISO 20022 CAMT formats; proprietary formats are converted before import.", "One parser instead of one per bank.", &["INGEST"], &[], &[]),
    ("AUD-01", "Immutable Audit Log", "pattern", "Every command and its outcome is appended to a write-once audit store with hash chaining.", "Regulators require tamper evidence.", &["LEDGER", "INGEST"], &[], &[]),
];

pub const POL4: &[(&str, &str, &str, &str, &[&str])] = &[
    (
        "PCI-01",
        "No Card Numbers At Rest",
        "hard",
        "Primary account numbers must never be persisted in any store.",
        &["INGEST"],
    ),
    (
        "RET-01",
        "Seven-Year Retention",
        "hard",
        "Ledger and audit data are retained for seven years and then purged by a reviewed job.",
        &["LEDGER"],
    ),
    (
        "SLO-01",
        "Posting Latency Objective",
        "soft",
        "The 99th percentile latency of POST /journal-entries is below 300 ms over 30 days.",
        &["LEDGER"],
    ),
    (
        "SLO-02",
        "Report Freshness",
        "soft",
        "Reporting read models lag the ledger by less than 60 seconds at the 95th percentile.",
        &["REPORTING"],
    ),
    (
        "DEP-01",
        "Pinned Dependencies",
        "hard",
        "All dependencies are locked to exact versions with checksums.",
        &[],
    ),
    (
        "LOG-01",
        "No Secrets In Logs",
        "hard",
        "Logs and traces must not contain credentials, account numbers or tokens.",
        &[],
    ),
];

pub const FND4: &[(&str, &str, &str, &[&str], &[&str])] = &[
    (
        "GOV-01",
        "Monorepo Layout",
        "The repository has services/, proto/ and deploy/ directories.",
        &["test -d services", "test -d proto", "test -d deploy"],
        &["DEC-ARCH-01"],
    ),
    (
        "GOV-02",
        "Protobuf Toolchain",
        "buf is configured with a buf.yaml at proto/.",
        &["test -f proto/buf.yaml", "buf lint proto"],
        &["DEC-API-02"],
    ),
    (
        "GOV-03",
        "Local Stack",
        "docker-compose.yml starts PostgreSQL and the broker for local development.",
        &["test -f docker-compose.yml", "docker compose config -q"],
        &["DEC-STORE-02", "DEC-EVENT-04"],
    ),
];

pub const DOM4: &[(&str, &str, &str)] = &[
    (
        "ACCT-01",
        "Ledger Account",
        "An account has a code, a currency, a normal balance side and an optional parent account.",
    ),
    (
        "JE-01",
        "Journal Entry",
        "A journal entry is an immutable set of two or more lines whose debits equal credits per currency.",
    ),
    (
        "TXN-01",
        "External Transaction",
        "An external transaction is a bank or card movement identified by source and source-assigned id.",
    ),
];

pub const POLS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "ACCESS-01",
        "WCAG 2.2 AA Conformance",
        "hard",
        "All user interfaces conform to WCAG 2.2 level AA.",
        "npx axe-core-cli http://localhost:3000",
    ),
    (
        "PRIV-01",
        "Personal Data Minimisation",
        "hard",
        "Only personal data required for a documented purpose is collected and stored.",
        "npm run test:privacy",
    ),
    (
        "PERF-01",
        "API Latency Objective",
        "soft",
        "The 95th percentile latency of every public endpoint stays below 400 ms.",
        "npm run test:latency",
    ),
    (
        "SEC-02",
        "Dependency Vulnerability Gate",
        "hard",
        "Builds fail when a dependency has a known critical vulnerability.",
        "npm audit --audit-level=critical",
    ),
    (
        "LOG-01",
        "Structured Logging",
        "soft",
        "All log lines are JSON objects with level, timestamp and trace id.",
        "npm run test:logs",
    ),
    (
        "I18N-01",
        "No Hard-Coded Strings",
        "soft",
        "User-visible text is read from translation catalogs, never inlined.",
        "npm run lint:i18n",
    ),
    (
        "RET-01",
        "Data Retention Limits",
        "hard",
        "Personal data is deleted or anonymised within 30 days of account closure.",
        "npm run test:retention",
    ),
    (
        "ERR-01",
        "Uniform Error Format",
        "soft",
        "All API errors use the problem+json media type with a stable code field.",
        "npm run test:errors",
    ),
    (
        "TEST-01",
        "Coverage Floor",
        "soft",
        "Line coverage of each module stays at or above 80 percent.",
        "npm run coverage -- --check",
    ),
    (
        "SEC-03",
        "No Secrets In Repository",
        "hard",
        "Secrets are never committed; scanners run on every push.",
        "gitleaks detect --no-banner",
    ),
    (
        "AVAIL-01",
        "Availability Target",
        "soft",
        "Monthly availability of customer-facing services is at least 99.9 percent.",
        "npm run test:slo",
    ),
    (
        "MOB-01",
        "Touch Target Size",
        "soft",
        "Interactive elements are at least 44 by 44 CSS pixels on touch devices.",
        "npm run test:touch",
    ),
    (
        "DOC-01",
        "Public API Documented",
        "soft",
        "Every public endpoint appears in the OpenAPI document with examples.",
        "npm run docs:check",
    ),
    (
        "AUDIT-01",
        "Security Event Auditing",
        "hard",
        "Logins, permission changes and exports are written to the audit log.",
        "npm run test:audit",
    ),
    (
        "BKP-01",
        "Backups Verified",
        "hard",
        "Backups are restored into a scratch environment nightly and checked.",
        "make verify-backup",
    ),
    (
        "COST-01",
        "Cost Tagging",
        "soft",
        "Every cloud resource carries tenant and service cost tags.",
        "make check-tags",
    ),
    (
        "LIC-01",
        "Approved Licences Only",
        "hard",
        "Dependencies use licences from the approved allowlist.",
        "npm run licence-check",
    ),
    (
        "MAIL-01",
        "Transactional Mail Limits",
        "soft",
        "No user receives more than 10 transactional emails per hour.",
        "npm run test:mail",
    ),
    (
        "RATE-01",
        "Public Rate Limits",
        "hard",
        "Anonymous clients are limited to 60 requests per minute per IP.",
        "npm run test:ratelimit",
    ),
    (
        "CSP-01",
        "Content Security Policy",
        "hard",
        "Pages ship a strict CSP without unsafe-inline scripts.",
        "npm run test:csp",
    ),
];

pub const CLINIC_E: &[(&str, &[&str], &[&str])] = &[
    (
        "patient",
        &["full_name text", "date_of_birth date", "email text", "phone text"],
        &[],
    ),
    (
        "provider",
        &["full_name text", "specialty text", "licence_no text"],
        &[],
    ),
    ("location", &["name text", "address text", "timezone text"], &[]),
    ("room", &["label text", "capacity int"], &["location"]),
    ("service", &["name text", "duration_min int", "price_minor bigint"], &[]),
    (
        "appointment",
        &["starts_at timestamptz", "ends_at timestamptz", "status text"],
        &["patient", "provider", "room", "service"],
    ),
    ("insurance plan", &["name text", "payer_code text"], &[]),
    (
        "coverage",
        &["member_no text", "valid_from date", "valid_to date"],
        &["patient", "insurance plan"],
    ),
    (
        "visit note",
        &["body text", "signed_at timestamptz"],
        &["appointment", "provider"],
    ),
    ("medication", &["name text", "form text", "strength text"], &[]),
    (
        "prescription",
        &["dose text", "refills int"],
        &["patient", "provider", "medication"],
    ),
    (
        "lab order",
        &["panel_code text", "status text"],
        &["patient", "provider"],
    ),
    (
        "invoice",
        &["total_minor bigint", "currency text", "status text"],
        &["appointment", "coverage"],
    ),
    (
        "payment",
        &["amount_minor bigint", "method text", "paid_at timestamptz"],
        &["invoice"],
    ),
];

pub const CLINIC_EV: &[(&str, &str)] = &[
    ("appointment booked", "appointment"),
    ("appointment cancelled", "appointment"),
    ("visit note signed", "visit note"),
    ("prescription issued", "prescription"),
    ("lab result received", "lab order"),
    ("invoice paid", "invoice"),
];

pub const CLINIC_DOM: &[(&str, &str, &str)] = &[
    (
        "SLOT",
        "Appointment Slot",
        "A slot is a bookable interval of one provider in one room; slots of the same provider never overlap.",
    ),
    (
        "ENC",
        "Encounter",
        "An encounter is the clinical record of one appointment, from check-in to signed visit note.",
    ),
    (
        "REF",
        "Referral",
        "A referral asks another provider to see a patient and carries the referring provider and reason.",
    ),
    (
        "CONS",
        "Consent",
        "Consent records which data categories a patient allowed which parties to see, with validity dates.",
    ),
    (
        "TRIAGE",
        "Triage Level",
        "Triage level is an ordinal urgency from 1 to 5 assigned at intake.",
    ),
    (
        "CLAIM",
        "Insurance Claim",
        "A claim bills part of an invoice to a coverage and follows submitted, accepted, rejected or paid.",
    ),
];

pub const CLINIC_FE: &[(&str, &str, &str)] = &[
    ("SCHED", "Scheduling", "Booking and managing appointments."),
    ("RECORDS", "Clinical Records", "Notes, prescriptions and lab orders."),
    ("BILLING", "Billing", "Invoices, payments and insurance claims."),
    ("PORTAL", "Patient Portal", "Self-service access for patients."),
];

pub const CLINIC_B: &[(&str, &[(&str, &str, &str, &str, Option<usize>)])] = &[
    ("SCHED", &[
        ("Book Appointment", "When a user picks a free slot and confirms, the system creates an appointment and emits an appointment booked event.", "API-APPOINTMENT", "DOM-SLOT-01", None),
        ("Prevent Double Booking", "When two users book the same slot concurrently, exactly one succeeds and the other receives a conflict error.", "API-APPOINTMENT", "DOM-SLOT-01", Some(1)),
        ("Cancel Appointment", "When a user cancels an appointment more than 24 hours ahead, the slot is released and a cancelled event is emitted.", "API-APPOINTMENT", "", Some(1)),
        ("Reschedule Appointment", "When a user moves an appointment to another free slot, the old slot is released atomically.", "API-APPOINTMENT", "DOM-SLOT-01", Some(1)),
        ("List Provider Availability", "When a user opens a provider calendar, free slots for the next 14 days are listed.", "API-PROVIDER", "DOM-SLOT-01", None),
        ("Send Appointment Reminder", "When an appointment is 24 hours away, the patient receives a reminder through their preferred channel.", "API-EVT-APPOINTMENT-BOOKED", "", Some(1)),
    ]),
    ("RECORDS", &[
        ("Write Visit Note", "When a provider saves a visit note, it is stored as a draft linked to the appointment.", "API-VISIT-NOTE", "DOM-ENC-01", None),
        ("Sign Visit Note", "When a provider signs a visit note, it becomes immutable and a note signed event is emitted.", "API-EVT-VISIT-NOTE-SIGNED", "DOM-ENC-01", Some(1)),
        ("Issue Prescription", "When a provider issues a prescription, it is stored and sent to the selected pharmacy.", "API-PRESCRIPTION", "", None),
        ("Order Lab Panel", "When a provider orders a lab panel, a lab order is created with status ordered.", "API-LAB-ORDER", "", None),
        ("Record Lab Result", "When a lab result arrives, the order status becomes resulted and the provider is notified.", "API-EVT-LAB-RESULT-RECEIVED", "", Some(3)),
        ("Create Referral", "When a provider refers a patient, the receiving provider sees the referral in their inbox.", "API-PATIENT", "DOM-REF-01", None),
    ]),
    ("BILLING", &[
        ("Generate Invoice", "When an appointment is marked complete, an invoice for the service price is generated.", "API-INVOICE", "", None),
        ("Apply Coverage", "When a patient has valid coverage on the appointment date, the insured portion is moved to an insurance claim.", "API-COVERAGE", "DOM-CLAIM-01", Some(0)),
        ("Submit Claim", "When a claim is submitted, it is sent to the payer and set to submitted.", "API-INSURANCE-PLAN", "DOM-CLAIM-01", Some(1)),
        ("Record Payment", "When a payment is recorded against an invoice, the open balance is reduced and a paid event is emitted at zero.", "API-PAYMENT", "", Some(0)),
        ("Refund Payment", "When an administrator refunds a payment, a negative payment is recorded and the invoice reopens.", "API-PAYMENT", "", Some(3)),
    ]),
    ("PORTAL", &[
        ("Patient Login", "When a patient authenticates with a verified phone number, the portal shows their upcoming appointments.", "API-PATIENT", "", None),
        ("Download Visit Summary", "When a patient requests a visit summary, a PDF of the signed note is downloaded.", "API-VISIT-NOTE", "DOM-CONS-01", None),
        ("Manage Consent", "When a patient changes a consent switch, the consent record is updated with effective date.", "API-PATIENT", "DOM-CONS-01", None),
        ("Pay Invoice Online", "When a patient pays an open invoice by card, a payment is recorded and a receipt is emailed.", "API-PAYMENT", "", None),
    ]),
];

pub const CLINIC_DEC: &[(&str, &str, &str, &str, &str, &[&str])] = &[
    (
        "DEC-CLIN-01",
        "Cursor Pagination Everywhere",
        "interface",
        "Every list endpoint uses opaque cursors and a limit capped at 200.",
        "Offsets drift while appointments change.",
        &["API-APPOINTMENT", "API-PATIENT"],
    ),
    (
        "DEC-CLIN-02",
        "FHIR-Aligned Naming",
        "interface",
        "Resource and field names follow HL7 FHIR vocabulary where an equivalent exists.",
        "Eases later integration with hospital systems.",
        &["API-PATIENT", "API-PRESCRIPTION", "API-LAB-ORDER"],
    ),
    (
        "DEC-CLIN-03",
        "Append-Only Clinical Notes",
        "pattern",
        "Signed visit notes are never updated; amendments are new rows referencing the original.",
        "Medico-legal requirements demand an intact history.",
        &["API-VISIT-NOTE"],
    ),
    (
        "DEC-CLIN-04",
        "UTC Timestamps",
        "pattern",
        "All timestamps are stored in UTC and rendered in the location timezone.",
        "Clinics in several timezones book against each other.",
        &["DM-APPOINTMENT", "DM-LOCATION"],
    ),
];

pub const CLINIC_POL: &[(&str, &str, &str, &str)] = &[
    (
        "PHI-01",
        "PHI Encrypted At Rest",
        "hard",
        "Columns holding protected health information are encrypted with per-tenant keys.",
    ),
    (
        "PHI-02",
        "PHI Access Audited",
        "hard",
        "Every read of a clinical record writes an audit row with user, purpose and time.",
    ),
    (
        "API-01",
        "Backward Compatible Changes",
        "soft",
        "Published API contracts change only additively within a major version.",
    ),
];

pub const CLINIC_FND: &[(&str, &str, &str, &[&str], &str)] = &[
    (
        "FND-DB-01",
        "Schema Migrations",
        "migrations/ holds ordered, forward-only SQL files applied by `make migrate`.",
        &["test -d migrations"],
        "DEC-DATA-01",
    ),
    (
        "FND-API-01",
        "OpenAPI Source",
        "api/openapi.yaml exists and is linted in CI.",
        &["test -f api/openapi.yaml", "npx spectral lint api/openapi.yaml"],
        "DEC-CLIN-02",
    ),
];

pub const DS_T: &[(&str, &str, &str)] = &[
    (
        "COLOR",
        "Brand Colours",
        "Brand-500 is #3b5bdb, brand-600 #364fc7 and brand-100 #edf2ff.",
    ),
    (
        "COLOR",
        "Neutral Scale",
        "Neutral steps 50 to 900 run from #f8f9fa to #212529 in ten even luminance steps.",
    ),
    ("COLOR", "Success Colours", "Success text is #2b8a3e on #ebfbee."),
    ("COLOR", "Warning Colours", "Warning text is #e67700 on #fff9db."),
    ("COLOR", "Danger Colours", "Danger text is #c92a2a on #fff5f5."),
    ("COLOR", "Info Colours", "Info text is #1971c2 on #e7f5ff."),
    (
        "COLOR",
        "Surface Colours",
        "Surface-base is neutral-50, surface-raised is white and surface-overlay is white at 96 percent.",
    ),
    (
        "COLOR",
        "Text Colours",
        "Text-primary is neutral-900, text-secondary neutral-600 and text-disabled neutral-400.",
    ),
    (
        "COLOR",
        "Border Colours",
        "Border-subtle is neutral-200 and border-strong neutral-400.",
    ),
    (
        "COLOR",
        "Focus Ring",
        "Focus ring is a 2px solid brand-500 outline with 2px offset.",
    ),
    (
        "TYPE",
        "Font Families",
        "Sans is Inter with system fallbacks; mono is JetBrains Mono.",
    ),
    (
        "TYPE",
        "Type Scale",
        "Sizes are 12, 14, 16, 20, 24, 32 and 40 px on a 1.25 modular ratio.",
    ),
    ("TYPE", "Font Weights", "Regular is 400, medium 500 and semibold 600."),
    ("TYPE", "Line Heights", "Body line height is 1.5; headings use 1.2."),
    (
        "TYPE",
        "Letter Spacing",
        "Uppercase labels use 0.04em tracking; other text uses none.",
    ),
    (
        "SPACE",
        "Spacing Scale",
        "Spacing steps are 4, 8, 12, 16, 24, 32, 48 and 64 px.",
    ),
    (
        "SPACE",
        "Control Heights",
        "Controls are 32, 40 or 48 px tall for small, medium and large.",
    ),
    (
        "SPACE",
        "Container Widths",
        "Content containers are capped at 640, 960 and 1200 px.",
    ),
    ("SHAPE", "Radius Scale", "Radii are 2, 4, 8 and 9999 px."),
    (
        "SHAPE",
        "Border Widths",
        "Borders are 1 px; focus and selection use 2 px.",
    ),
    ("ELEV", "Shadow Low", "Low shadow is 0 1px 2px rgba(0,0,0,0.08)."),
    ("ELEV", "Shadow Medium", "Medium shadow is 0 4px 12px rgba(0,0,0,0.12)."),
    ("ELEV", "Shadow High", "High shadow is 0 12px 32px rgba(0,0,0,0.18)."),
    (
        "ELEV",
        "Z-Index Layers",
        "Layers are dropdown 1000, sticky 1100, overlay 1200, modal 1300 and toast 1400.",
    ),
    ("MOTION", "Durations", "Durations are 100, 200 and 300 ms."),
    (
        "MOTION",
        "Easing Curves",
        "Standard easing is cubic-bezier(0.2, 0, 0, 1); exit easing is cubic-bezier(0.4, 0, 1, 1).",
    ),
    (
        "MOTION",
        "Reduced Motion",
        "When prefers-reduced-motion is set, transitions are limited to opacity at 100 ms.",
    ),
    ("BP", "Breakpoints", "Breakpoints are 480, 768, 1024 and 1440 px."),
    (
        "BP",
        "Density Modes",
        "Compact density reduces control heights and spacing by one step.",
    ),
    (
        "COLOR",
        "Dark Theme Mapping",
        "Dark theme inverts neutral steps and lowers brand-500 luminance by 10 percent.",
    ),
    (
        "COLOR",
        "Data Visualisation Palette",
        "Eight categorical colours with at least 3:1 contrast against surface-base.",
    ),
    (
        "TYPE",
        "Code Block Style",
        "Code blocks use mono at 13 px on neutral-100 with 8 px radius.",
    ),
    (
        "MOTION",
        "Skeleton Shimmer",
        "Skeleton shimmer cycles every 1.4 s and stops under reduced motion.",
    ),
];

pub const DS_C: &[(&str, &str, &str, &str, &[&str], &[&str])] = &[
    ("BUTTON", "Button", "DS-INPUT", "Buttons come in primary, secondary, ghost and danger variants and small, medium and large sizes; disabled buttons are not focusable.", &["COLOR", "SPACE", "SHAPE"], &[]),
    ("ICONBTN", "Icon Button", "DS-INPUT", "Icon buttons are square, require an aria-label and use the icon set.", &["COLOR", "SPACE"], &["BUTTON"]),
    ("INPUT", "Text Input", "DS-INPUT", "Text inputs show default, hover, focus, error and disabled states with an inline error message slot.", &["COLOR", "TYPE", "SPACE"], &[]),
    ("TEXTAREA", "Textarea", "DS-INPUT", "Textareas auto-grow up to ten rows and then scroll.", &["COLOR", "TYPE"], &["INPUT"]),
    ("SELECT", "Select", "DS-INPUT", "Selects open a listbox, support type-ahead and close on Escape.", &["COLOR", "ELEV"], &["INPUT"]),
    ("CHECKBOX", "Checkbox", "DS-INPUT", "Checkboxes support checked, unchecked and indeterminate states with a 24 px hit area.", &["COLOR", "SHAPE"], &[]),
    ("RADIO", "Radio Group", "DS-INPUT", "Radio groups allow one selection and arrow-key navigation.", &["COLOR", "SHAPE"], &[]),
    ("SWITCH", "Switch", "DS-INPUT", "Switches toggle immediately and expose role=switch.", &["COLOR", "MOTION"], &[]),
    ("SLIDER", "Slider", "DS-INPUT", "Sliders support keyboard steps of 1 and 10 and show the value in a tooltip.", &["COLOR", "SPACE"], &["TOOLTIP"]),
    ("FIELD", "Form Field", "DS-INPUT", "A form field pairs a label, control, hint and error message with correct aria wiring.", &["TYPE", "SPACE"], &["INPUT"]),
    ("COMBOBOX", "Combobox", "DS-INPUT", "Comboboxes filter options as the user types and announce result counts.", &["COLOR", "ELEV"], &["INPUT", "POPOVER"]),
    ("DATEPICK", "Date Picker", "DS-INPUT", "Date pickers accept typed ISO dates or a calendar popup with month navigation.", &["COLOR", "SPACE"], &["INPUT", "POPOVER"]),
    ("UPLOAD", "File Upload", "DS-INPUT", "File uploads accept drag and drop and show per-file progress.", &["COLOR", "SPACE"], &["BUTTON", "PROGRESS"]),
    ("MODAL", "Modal Dialog", "DS-OVERLAY", "Modals trap focus, close on Escape and restore focus to the trigger.", &["ELEV", "MOTION", "COLOR"], &[]),
    ("DRAWER", "Drawer", "DS-OVERLAY", "Drawers slide from an edge, trap focus and support three widths.", &["ELEV", "MOTION"], &["MODAL"]),
    ("POPOVER", "Popover", "DS-OVERLAY", "Popovers anchor to a trigger, flip when clipped and close on outside click.", &["ELEV", "SHAPE"], &[]),
    ("TOOLTIP", "Tooltip", "DS-OVERLAY", "Tooltips appear after 400 ms of hover or on focus and never contain interactive content.", &["ELEV", "TYPE"], &[]),
    ("TOAST", "Toast", "DS-OVERLAY", "Toasts auto-dismiss after 5 seconds unless they contain an action, and are announced politely.", &["ELEV", "MOTION", "COLOR"], &[]),
    ("DROPDOWN", "Dropdown Menu", "DS-OVERLAY", "Dropdown menus open from a button and support arrow-key navigation and typeahead.", &["ELEV", "COLOR"], &["POPOVER"]),
    ("ALERT", "Alert", "DS-OVERLAY", "Alerts carry a severity icon, title and optional action, and use role=alert for errors.", &["COLOR", "SPACE"], &[]),
    ("CONFIRM", "Confirm Dialog", "DS-OVERLAY", "Confirm dialogs name the action in the confirm button and focus the safe option first.", &["COLOR", "SPACE"], &["MODAL", "BUTTON"]),
    ("CARD", "Card", "DS-LAYOUT", "Cards group related content with optional header, media and footer slots.", &["ELEV", "SHAPE", "SPACE"], &[]),
    ("TABLE", "Data Table", "DS-LAYOUT", "Tables support sortable headers, sticky headers and row selection with keyboard access.", &["TYPE", "COLOR", "SPACE"], &[]),
    ("PAGER", "Pagination", "DS-LAYOUT", "Pagination shows page links with ellipsis and previous/next buttons.", &["SPACE", "TYPE"], &["BUTTON"]),
    ("TABS", "Tabs", "DS-LAYOUT", "Tabs follow the WAI-ARIA tabs pattern with automatic activation.", &["COLOR", "MOTION"], &[]),
    ("ACCORD", "Accordion", "DS-LAYOUT", "Accordions animate height changes and allow single or multiple open panels.", &["MOTION", "SPACE"], &[]),
    ("NAVBAR", "Navigation Bar", "DS-LAYOUT", "The navigation bar collapses into a drawer below 768 px.", &["BP", "COLOR"], &["DRAWER", "ICONBTN"]),
    ("SIDEBAR", "Sidebar", "DS-LAYOUT", "The sidebar supports nested items and a collapsed icon-only mode.", &["SPACE", "COLOR"], &["ICONBTN"]),
    ("CRUMBS", "Breadcrumbs", "DS-LAYOUT", "Breadcrumbs truncate the middle items on narrow screens.", &["TYPE", "SPACE"], &[]),
    ("BADGE", "Badge", "DS-LAYOUT", "Badges show a count or status and cap counts at 99+.", &["COLOR", "SHAPE"], &[]),
    ("AVATAR", "Avatar", "DS-LAYOUT", "Avatars fall back from image to initials and are 24, 32 or 48 px.", &["SHAPE", "COLOR"], &[]),
    ("SPINNER", "Spinner", "DS-LAYOUT", "Spinners are announced with role=status and stop under reduced motion.", &["MOTION", "COLOR"], &[]),
    ("SKELETON", "Skeleton", "DS-LAYOUT", "Skeletons mirror the layout of the content they replace.", &["MOTION", "COLOR"], &[]),
    ("PROGRESS", "Progress Bar", "DS-LAYOUT", "Progress bars show determinate or indeterminate progress with an accessible value.", &["COLOR", "SHAPE"], &[]),
    ("EMPTY", "Empty State", "DS-LAYOUT", "Empty states pair an illustration, a sentence and a primary action.", &["TYPE", "SPACE"], &["BUTTON"]),
    ("LINK", "Link", "DS-LAYOUT", "Links are underlined by default and mark external destinations with an icon.", &["COLOR", "TYPE"], &[]),
    ("TAG", "Tag", "DS-LAYOUT", "Tags may be removable and truncate after 24 characters.", &["COLOR", "SHAPE"], &[]),
    ("DIVIDER", "Divider", "DS-LAYOUT", "Dividers use border-subtle and are hidden from assistive technology unless they separate regions.", &["COLOR", "SPACE"], &[]),
    ("MENUBAR", "Context Menu", "DS-OVERLAY", "Context menus open on right click or the menu key at the pointer or focus position.", &["ELEV", "COLOR"], &["DROPDOWN"]),
    ("BANNER", "Banner", "DS-OVERLAY", "Banners sit above the page header, persist until dismissed and use role=region.", &["COLOR", "SPACE"], &["ALERT"]),
    ("CALENDAR", "Calendar Grid", "DS-INPUT", "Calendar grids support arrow-key date navigation and disabled date ranges.", &["COLOR", "SPACE"], &[]),
    ("RATING", "Rating", "DS-INPUT", "Ratings accept half steps by keyboard and expose the value as text.", &["COLOR", "SPACE"], &[]),
    ("SEGMENT", "Segmented Control", "DS-INPUT", "Segmented controls behave as a radio group with button styling.", &["COLOR", "SHAPE"], &["RADIO"]),
    ("STEPPER", "Stepper", "DS-LAYOUT", "Steppers show completed, current and upcoming steps and are keyboard navigable.", &["COLOR", "TYPE"], &[]),
];

pub const DS_BH: &[(&str, &str, &str, &[&str])] = &[
    (
        "DS-INPUT",
        "Focus Ring Visible",
        "When any form control receives keyboard focus, the focus ring token is rendered around it.",
        &["UI-INPUT-01", "UI-BUTTON-01"],
    ),
    (
        "DS-INPUT",
        "Validation Message Announced",
        "When a form field becomes invalid, its error message is announced by screen readers.",
        &["UI-FIELD-01"],
    ),
    (
        "DS-INPUT",
        "Disabled Controls Skipped",
        "When tabbing through a form, disabled controls are skipped.",
        &["UI-BUTTON-01"],
    ),
    (
        "DS-OVERLAY",
        "Escape Closes Overlay",
        "When the user presses Escape in an open overlay, the topmost overlay closes.",
        &["UI-MODAL-01", "UI-POPOVER-01"],
    ),
    (
        "DS-OVERLAY",
        "Focus Returns To Trigger",
        "When an overlay closes, focus returns to the element that opened it.",
        &["UI-MODAL-01"],
    ),
    (
        "DS-OVERLAY",
        "Toast Stack Order",
        "When several toasts are shown, the newest appears nearest the screen edge and at most three are visible.",
        &["UI-TOAST-01"],
    ),
    (
        "DS-LAYOUT",
        "Table Row Selection",
        "When the user presses Space on a focused row, the row selection toggles.",
        &["UI-TABLE-01"],
    ),
    (
        "DS-LAYOUT",
        "Responsive Navigation",
        "When the viewport narrows below 768 px, the navigation collapses to a menu button.",
        &["UI-NAVBAR-01"],
    ),
    (
        "DS-LAYOUT",
        "Theme Switch",
        "When the user toggles dark mode, all components restyle without a reload.",
        &["UI-CARD-01"],
    ),
    (
        "DS-LAYOUT",
        "Reduced Motion Respected",
        "When the system requests reduced motion, animations are replaced by opacity changes.",
        &["UI-SPINNER-01", "UI-SKELETON-01"],
    ),
];

pub const DS_POL: &[(&str, &str, &str, &str, &str, &[&str])] = &[
    (
        "A11Y-01",
        "Colour Contrast AA",
        "hard",
        "Text and interactive boundaries meet WCAG AA contrast against their backgrounds.",
        "npx axe-core-cli http://localhost:6006",
        &["DS-INPUT", "DS-OVERLAY", "DS-LAYOUT"],
    ),
    (
        "MOTION-01",
        "Motion Is Optional",
        "hard",
        "No information is conveyed by motion alone and all motion honours prefers-reduced-motion.",
        "npm run test:motion",
        &["DS-OVERLAY"],
    ),
    (
        "BUNDLE-01",
        "Component Bundle Budget",
        "soft",
        "Each component adds less than 6 kB gzipped to a consuming bundle.",
        "npm run size-limit",
        &["DS-LAYOUT"],
    ),
    (
        "API-01",
        "Stable Component Props",
        "soft",
        "Prop names and variants only change in major releases.",
        "npm run test:api-surface",
        &["DS-INPUT"],
    ),
];

pub const DS_DEC: &[(&str, &str, &str, &str, &str, &[&str])] = &[
    (
        "DEC-DS-01",
        "Headless Primitives",
        "architecture",
        "Components wrap Radix primitives for behavior and add styling through tokens.",
        "Accessibility semantics are hard to get right and well solved by existing primitives.",
        &["DS-OVERLAY", "DS-INPUT"],
    ),
    (
        "DEC-DS-02",
        "CSS Custom Properties For Tokens",
        "interface",
        "Tokens are published as CSS custom properties on :root and [data-theme].",
        "Runtime theming without rebuilds.",
        &["TOKENS"],
    ),
    (
        "DEC-DS-03",
        "Storybook As Spec Surface",
        "stack",
        "Every component has a Storybook story per state, used for visual regression.",
        "Stories double as living documentation and test fixtures.",
        &["DS-LAYOUT"],
    ),
];

pub const PIPE_ST: &[(&str, &str, &[&str], &[&str])] = &[
    ("CHECKOUT", "Checkout Source", &[], &[]),
    ("INSTALL", "Install Dependencies", &["CHECKOUT"], &["LOCK"]),
    ("LINT", "Lint", &["INSTALL"], &[]),
    ("TYPES", "Type Check", &["INSTALL"], &[]),
    ("UNIT", "Unit Tests", &["INSTALL"], &["FIXT"]),
    ("BUILD", "Build Packages", &["LINT", "TYPES", "UNIT"], &[]),
    ("IMAGE", "Build Container Image", &["BUILD"], &["BASE"]),
    ("SBOM", "Generate SBOM", &["IMAGE"], &[]),
    ("VULN", "Vulnerability Scan", &["IMAGE"], &["VULNDB"]),
    ("LICENCE", "Licence Scan", &["SBOM"], &["LICALLOW"]),
    ("SIGN", "Sign Image", &["VULN", "LICENCE"], &[]),
    ("SCHEMA", "Schema Migration Check", &["BUILD"], &["SCHEMAS"]),
    ("CONTRACT", "Data Contract Tests", &["BUILD"], &["REGISTRY", "OPENAPI"]),
    ("INTEG", "Integration Tests", &["IMAGE", "SCHEMA"], &["FIXT"]),
    (
        "GOLDEN",
        "Golden Dataset Diff",
        &["INTEG"],
        &["GOLD1", "GOLD2", "GOLD3"],
    ),
    ("LOAD", "Load Test", &["INTEG"], &["K6"]),
    (
        "STAGE",
        "Deploy To Staging",
        &["SIGN", "GOLDEN", "CONTRACT"],
        &["TFPLAN"],
    ),
    ("SMOKE", "Smoke Test Staging", &["STAGE"], &[]),
    ("CHAOS", "Chaos Experiments", &["SMOKE"], &["CHAOSCFG"]),
    ("COST", "Cost Estimate", &["STAGE"], &["TFPLAN"]),
    ("CANARY", "Canary Release", &["SMOKE", "LOAD", "CHAOS"], &["SLO"]),
    ("PROMOTE", "Promote To Production", &["CANARY", "COST"], &[]),
    ("VERIFY", "Post-Deploy Verification", &["PROMOTE"], &[]),
    ("ROLLBACK", "Rollback Drill", &["STAGE"], &[]),
    ("BACKUP", "Backup Restore Check", &["STAGE"], &[]),
    ("DOCS", "Build Documentation", &["BUILD"], &["OPENAPI"]),
    ("NOTES", "Draft Release Notes", &["PROMOTE"], &[]),
    ("PUBLISH", "Publish Packages", &["SIGN", "DOCS"], &[]),
    (
        "ARCHIVE",
        "Archive Evidence Bundle",
        &["VERIFY", "PUBLISH", "NOTES"],
        &[],
    ),
];

pub const PIPE_AR: &[(&str, &str, &str, &str)] = &[
    ("LOCK", "Dependency Lockfile", "pnpm-lock.yaml", "lockfile"),
    ("FIXT", "Test Fixtures", "tests/fixtures.tar.zst", "tar.zst"),
    (
        "BASE",
        "Base Image Digest",
        "registry.example.com/base@sha256",
        "oci-digest",
    ),
    (
        "VULNDB",
        "Vulnerability Database Snapshot",
        "s3://sec/vulndb-2026-03.db",
        "sqlite",
    ),
    ("LICALLOW", "Licence Allowlist", "policy/licences.json", "json"),
    ("SCHEMAS", "Warehouse Schema Snapshot", "warehouse/schema.sql", "sql"),
    (
        "REGISTRY",
        "Schema Registry Export",
        "s3://data/registry-export.json",
        "json",
    ),
    ("OPENAPI", "OpenAPI Document", "api/openapi.yaml", "openapi"),
    (
        "GOLD1",
        "Golden Dataset Orders",
        "s3://golden/orders-v4.parquet",
        "parquet",
    ),
    (
        "GOLD2",
        "Golden Dataset Customers",
        "s3://golden/customers-v4.parquet",
        "parquet",
    ),
    (
        "GOLD3",
        "Golden Dataset Events",
        "s3://golden/events-v4.parquet",
        "parquet",
    ),
    ("K6", "Load Scenarios", "perf/scenarios.js", "k6"),
    (
        "TFPLAN",
        "Terraform Plan Baseline",
        "infra/plan.baseline.json",
        "terraform-plan",
    ),
    ("CHAOSCFG", "Chaos Experiment Set", "chaos/experiments.yaml", "yaml"),
    ("SLO", "SLO Definitions", "ops/slo.yaml", "yaml"),
    ("DBT", "dbt Project Snapshot", "warehouse/dbt.tar.zst", "tar.zst"),
    (
        "RUNNER",
        "CI Runner Image",
        "registry.example.com/runner@sha256",
        "oci-digest",
    ),
    ("SEEDS", "Seed Data", "warehouse/seeds.tar.zst", "tar.zst"),
    ("ALERTS", "Alert Rule Pack", "ops/alerts.yaml", "yaml"),
    ("DASH", "Dashboard Definitions", "ops/dashboards.json", "json"),
    ("TOOLCHAIN", "Toolchain Versions", ".tool-versions", "text"),
    ("TZDATA", "Timezone Database", "vendor/tzdata-2026a", "tzdata"),
    ("CERTS", "Trust Store Bundle", "vendor/ca-bundle.pem", "pem"),
    (
        "GEOIP",
        "GeoIP Database Snapshot",
        "s3://vendor/geoip-2026-03.mmdb",
        "mmdb",
    ),
    ("FXRATES", "FX Rates Snapshot", "s3://vendor/fx-2026-03-01.csv", "csv"),
    ("MASK", "PII Masking Rules", "policy/masking.yaml", "yaml"),
    ("CHANGELOG", "Changelog Baseline", "CHANGELOG.md", "markdown"),
    ("HELM", "Helm Chart Values", "deploy/values.yaml", "yaml"),
];

pub const PIPE_EQ: &[(&str, &str, &str, &[&str])] = &[
    (
        "BUILD",
        "Reproducible Build",
        "Two builds of the same commit produce byte-identical container image digests.",
        &["PIPE-IMAGE", "PIPE-SIGN"],
    ),
    (
        "DATA",
        "Dataset Equivalence",
        "Outputs for the golden datasets match the pinned expectations row for row, ignoring audit columns.",
        &["PIPE-GOLDEN"],
    ),
    (
        "API",
        "API Equivalence",
        "Every operation in the pinned OpenAPI document returns responses that validate against its schema.",
        &["PIPE-CONTRACT"],
    ),
    (
        "PERF",
        "Performance Equivalence",
        "Under the pinned load scenarios the 95th percentile latency is within 10 percent of the baseline.",
        &["PIPE-LOAD"],
    ),
    (
        "SEC",
        "Security Equivalence",
        "No critical vulnerability and no unapproved licence is present in the release.",
        &["PIPE-VULN", "PIPE-LICENCE"],
    ),
    (
        "OPS",
        "Operational Equivalence",
        "Rollback, backup restore and chaos experiments succeed within their recorded time limits.",
        &["PIPE-ROLLBACK", "PIPE-BACKUP", "PIPE-CHAOS"],
    ),
    (
        "SCHEMA",
        "Schema Equivalence",
        "Applying all migrations to an empty database yields the pinned warehouse schema.",
        &["PIPE-SCHEMA"],
    ),
];

pub const PIPE_FE: &[(&str, &str, &str, &[&str])] = &[
    (
        "ORCH",
        "Orchestration",
        "Scheduling and running data pipelines.",
        &["dag", "task run", "schedule"],
    ),
    (
        "QUALITY",
        "Data Quality",
        "Expectations and anomaly detection.",
        &["expectation", "check run", "anomaly"],
    ),
    (
        "LINEAGE",
        "Lineage",
        "Tracking where data comes from.",
        &["dataset", "column", "lineage edge"],
    ),
    (
        "SERVING",
        "Serving",
        "Exposing curated data to consumers.",
        &["query", "materialised view", "api endpoint"],
    ),
    (
        "DGOV",
        "Data Governance",
        "Classification and access control.",
        &["classification", "access grant", "retention rule"],
    ),
    (
        "RELMGT",
        "Release Management",
        "Promoting platform versions.",
        &["release", "environment", "rollback plan"],
    ),
];

pub const PIPE_DEC: &[(&str, &str, &str, &str, &str, &[&str])] = &[
    (
        "STORE",
        "Lakehouse On Parquet",
        "stack",
        "Curated data is stored as partitioned Parquet tables with an open table format.",
        "Avoids warehouse lock-in and keeps storage cheap.",
        &["SERVING"],
    ),
    (
        "ORCH",
        "Airflow For Orchestration",
        "stack",
        "Pipelines are Airflow DAGs defined in code and deployed with the platform.",
        "The team already runs Airflow.",
        &["ORCH"],
    ),
    (
        "DBT",
        "dbt For Transformations",
        "pattern",
        "SQL transformations are dbt models with tests; no ad-hoc SQL runs in production.",
        "Tests and lineage come for free.",
        &["QUALITY", "LINEAGE"],
    ),
    (
        "REG",
        "Schema Registry Contracts",
        "interface",
        "Producers publish schemas to a registry and consumers pin compatible versions.",
        "Breaking changes must surface in CI.",
        &["QUALITY", "SERVING"],
    ),
    (
        "LIN",
        "OpenLineage Events",
        "interface",
        "Jobs emit OpenLineage events to a central collector.",
        "Vendor-neutral lineage.",
        &["LINEAGE"],
    ),
    (
        "ENV",
        "Three Environments",
        "architecture",
        "The platform runs in dev, staging and production, with identical infrastructure code.",
        "Parity reduces surprises at release.",
        &["RELMGT"],
    ),
    (
        "CAN",
        "Canary Before Promotion",
        "pattern",
        "Production releases serve 5 percent of traffic for 30 minutes before full promotion.",
        "Limits blast radius.",
        &["RELMGT"],
    ),
    (
        "MASK",
        "Mask PII Outside Production",
        "pattern",
        "Non-production copies of data are masked with the pinned masking rules.",
        "Protects personal data in lower environments.",
        &["DGOV"],
    ),
];

pub const PIPE_POL: &[(&str, &str, &str, &str, &[&str])] = &[
    (
        "SUPPLY-01",
        "Signed Images Only",
        "hard",
        "Only signed container images may be deployed.",
        &["BUILD", "RELEASE"],
    ),
    (
        "EVID-01",
        "Evidence Retained",
        "hard",
        "Every release stores its evidence bundle for two years.",
        &["RELEASE"],
    ),
    (
        "FLAKE-01",
        "Flaky Test Quarantine",
        "soft",
        "Tests failing intermittently are quarantined within one working day.",
        &["BUILD"],
    ),
    (
        "TIME-01",
        "Pipeline Duration Budget",
        "soft",
        "The pipeline finishes within 45 minutes at the 90th percentile.",
        &["BUILD", "RELEASE"],
    ),
    (
        "PII-01",
        "No Raw PII In Logs",
        "hard",
        "Pipeline logs never contain raw personal data.",
        &["BUILD", "RELEASE"],
    ),
    (
        "FRESH-01",
        "Data Freshness",
        "soft",
        "Curated tables are refreshed within their declared freshness window.",
        &["SERVING", "ORCH"],
    ),
    (
        "ACC-01",
        "Access Reviews",
        "hard",
        "Access grants are reviewed every quarter and unused grants are revoked.",
        &["DGOV"],
    ),
    (
        "PIN-01",
        "Everything Pinned",
        "hard",
        "Every external input to a build is pinned by content hash.",
        &["BUILD"],
    ),
    (
        "COST-01",
        "Budget Alerts",
        "soft",
        "A monthly budget alert fires at 80 percent of the allocation.",
        &["RELEASE"],
    ),
    (
        "DRILL-01",
        "Quarterly Drills",
        "soft",
        "Rollback and restore drills run at least once per quarter.",
        &["RELMGT"],
    ),
];

pub const PIPE_FND: &[(&str, &str, &str, &[&str], &str)] = &[
    (
        "REPO",
        "Repository Layout",
        "The repository has pipelines/, warehouse/, infra/ and ops/ directories.",
        &["test -d pipelines", "test -d warehouse", "test -d infra", "test -d ops"],
        "DEC-ORCH-01",
    ),
    (
        "TOOLS",
        "Toolchain Manifest",
        ".tool-versions pins the versions of all build tools.",
        &["test -f .tool-versions"],
        "DEC-DBT-01",
    ),
    (
        "MAKE",
        "Makefile Entry Points",
        "A Makefile exposes one target per pipeline stage.",
        &["make -n stage-lint"],
        "DEC-ENV-01",
    ),
    (
        "IAC",
        "Infrastructure As Code",
        "infra/ contains Terraform modules for each environment.",
        &["test -d infra/modules", "terraform -chdir=infra validate"],
        "DEC-ENV-01",
    ),
    (
        "CI",
        "CI Entrypoint",
        "A CI workflow invokes the pipeline for every push and tag.",
        &["test -f .github/workflows/pipeline.yml"],
        "DEC-ORCH-01",
    ),
    (
        "EVID",
        "Evidence Store Bucket",
        "An evidence bucket with versioning enabled exists per environment.",
        &["terraform -chdir=infra output evidence_bucket"],
        "DEC-STORE-01",
    ),
];
