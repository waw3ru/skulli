import { Component, ElementRef, OnInit, ViewChild, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { AppStateService } from '../../core/app-state.service';
import { TauriApiService, extractError } from '../../core/tauri-api.service';
import {
  FeesBoardView,
  LearnerFeeRow,
  MpesaConfig,
  ReceiptListItem,
  ReceiptView,
  RecordPaymentInput,
} from '../../core/models';

@Component({
  selector: 'app-fees',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Fees & Receipts</h1>
          <p class="subtitle">
            Term balances, payments, receipts, payment plans & optional M-Pesa STK Push.
            @if (board()?.fees_due_date) {
              <span>· Due {{ board()?.fees_due_date }}</span>
            }
          </p>
        </div>
        <div class="head-actions">
          <select aria-label="Select term" [ngModel]="selectedTermId()" (ngModelChange)="onTermChange($event)">
            @for (t of board()?.terms || []; track t.id) {
              <option [ngValue]="t.id">{{ t.name }}</option>
            }
          </select>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportSummary('csv')">Export CSV</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportSummary('xlsx')">Export XLSX</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="refresh()">Refresh</button>
        </div>
      </div>

      @if (error()) {
        <div class="banner banner-error" role="alert">{{ error() }}</div>
      }
      @if (notice()) {
        <div class="banner banner-success" role="status">{{ notice() }}</div>
      }

      @if (loading() && !board()) {
        <div class="card">Loading fees board…</div>
      } @else if (board(); as b) {
        <div class="kpi-row">
          <div class="kpi-card">
            <span class="kpi-label">Billed ({{ b.term_name }})</span>
            <span class="kpi-val">{{ fmt(b.billed_minor) }}</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">Collected</span>
            <span class="kpi-val kpi-green">{{ fmt(b.paid_minor) }}</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">Balance Outstanding</span>
            <span class="kpi-val kpi-copper">{{ fmt(b.balance_minor) }}</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">Overdue</span>
            <span class="kpi-val kpi-red">{{ b.overdue_learners }} learners</span>
            <span class="kpi-sub">{{ fmt(b.overdue_minor) }}</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">Active Payment Plans</span>
            <span class="kpi-val">{{ b.plan_learners }}</span>
          </div>
        </div>

        <div class="split-top">
          <section class="card">
            <h2>By Class</h2>
            <div class="table-wrap" tabindex="0" role="region" aria-label="Fees by class">
              <table class="data-table">
                <thead>
                  <tr>
                    <th>Class</th>
                    <th class="num">Learners</th>
                    <th class="num">Billed</th>
                    <th class="num">Paid</th>
                    <th class="num">Balance</th>
                    <th class="num">Overdue</th>
                    <th class="num">Plans</th>
                  </tr>
                </thead>
                <tbody>
                  @for (c of b.classes; track c.class_id) {
                    <tr [class.row-selected]="selectedClassId() === c.class_id" (click)="toggleClassFilter(c.class_id)">
                      <th>{{ c.code }}</th>
                      <td class="num">{{ c.learner_count }}</td>
                      <td class="num">{{ fmt(c.billed_minor) }}</td>
                      <td class="num">{{ fmt(c.paid_minor) }}</td>
                      <td class="num">{{ fmt(c.balance_minor) }}</td>
                      <td class="num">{{ c.overdue_count || '—' }}</td>
                      <td class="num">{{ c.plan_count || '—' }}</td>
                    </tr>
                  }
                </tbody>
              </table>
            </div>
          </section>

          <section class="card">
            <h2>Today's Receipts ({{ b.as_of_date }})</h2>
            @if (b.today_receipts.length === 0) {
              <p class="empty-note">No receipts recorded on {{ b.as_of_date }} yet.</p>
            } @else {
              <div class="table-wrap" tabindex="0" role="region" aria-label="Today's receipts">
                <table class="data-table">
                  <thead>
                    <tr>
                      <th>Receipt</th>
                      <th>Learner</th>
                      <th>Method</th>
                      <th class="num">Amount</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (r of b.today_receipts; track r.payment_id) {
                      <tr [class.voided-row]="r.is_voided">
                        <th>{{ r.receipt_no }}</th>
                        <td>{{ r.learner_name }} <span class="muted">({{ r.class_code }})</span></td>
                        <td>{{ r.method_name }}</td>
                        <td class="num">{{ fmt(r.amount_minor) }}</td>
                        <td class="num">
                          <button type="button" class="btn btn-secondary btn-xs" (click)="openReceipt(r.payment_id)">View</button>
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            }
          </section>
        </div>

        <div class="split-bottom">
          <section class="card">
            <div class="card-head">
              <h2>Who Owes What @if (selectedClassId()) { <span class="badge badge-plum">Filtered</span> }</h2>
              <div class="filter-row">
                <input
                  type="search"
                  placeholder="Search learner or class…"
                  [ngModel]="search()"
                  (ngModelChange)="onSearchChange($event)"
                />
                @if (selectedClassId()) {
                  <button type="button" class="btn btn-secondary btn-sm" (click)="toggleClassFilter(null)">Clear class</button>
                }
              </div>
            </div>
            <div class="table-wrap tall" tabindex="0" role="region" aria-label="Learners owing fees">
              <table class="data-table">
                <thead>
                  <tr>
                    <th>Learner</th>
                    <th>Class</th>
                    <th class="num">Billed</th>
                    <th class="num">Paid</th>
                    <th class="num">Balance</th>
                    <th>Status</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  @for (row of b.owes_rows; track row.learner_id) {
                    <tr>
                      <th>{{ row.full_name }}<div class="muted small">{{ row.learner_no }}</div></th>
                      <td>{{ row.class_code }}</td>
                      <td class="num">{{ fmt(row.billed_minor) }}</td>
                      <td class="num">{{ fmt(row.paid_minor) }}</td>
                      <td class="num"><strong>{{ fmt(row.balance_minor) }}</strong></td>
                      <td>
                        @if (row.is_overdue) {
                          <span class="badge badge-red">Overdue</span>
                        } @else if (row.has_payment_plan) {
                          <span class="badge badge-plum">Plan ({{ row.plan_next_due }})</span>
                        } @else if (row.balance_minor > 0) {
                          <span class="badge badge-amber">Part paid</span>
                        } @else {
                          <span class="badge badge-green">Paid</span>
                        }
                      </td>
                      <td class="num nowrap">
                        <button type="button" class="btn btn-primary btn-xs" (click)="prefillPayment(row)">Pay</button>
                        @if (row.last_payment_id) {
                          <button type="button" class="btn btn-secondary btn-xs" (click)="openReceipt(row.last_payment_id!)">Receipt</button>
                        }
                      </td>
                    </tr>
                  }
                </tbody>
              </table>
            </div>
          </section>

          <div class="side-stack">
            <section class="card">
              <h2>Record Payment</h2>
              <form class="form-grid" (ngSubmit)="submitPayment(false)">
                <div class="field span-2">
                  <label for="pay-learner">Learner</label>
                  <select id="pay-learner" name="learner_id" [(ngModel)]="payForm.learner_id" (ngModelChange)="onLearnerSelected($event)" required>
                    <option [ngValue]="0" disabled>Select a learner…</option>
                    @for (l of b.learners_picker; track l.learner_id) {
                      <option [ngValue]="l.learner_id">
                        {{ l.full_name }} ({{ l.class_code }}) — Bal {{ fmt(l.balance_minor) }}
                      </option>
                    }
                  </select>
                </div>

                <div class="field">
                  <label for="pay-amt">Amount ({{ b.currency_symbol.trim() }})</label>
                  <input id="pay-amt" name="amount" type="number" min="1" step="any" [(ngModel)]="payForm.amount_major" required />
                </div>
                <div class="field">
                  <label for="pay-date">Payment Date</label>
                  <input id="pay-date" name="payment_date" type="date" [(ngModel)]="payForm.payment_date" required />
                </div>

                <div class="field">
                  <label for="pay-method">Method</label>
                  <select id="pay-method" name="pay_method_id" [(ngModel)]="payForm.pay_method_id" required>
                    @for (m of b.pay_methods; track m.id) {
                      <option [ngValue]="m.id">{{ m.name }}</option>
                    }
                  </select>
                </div>
                <div class="field">
                  <label for="pay-ref">Reference / M-Pesa Code</label>
                  <input id="pay-ref" name="reference" [(ngModel)]="payForm.reference" placeholder="e.g. TGH48X29PL" />
                </div>

                <div class="field">
                  <label for="pay-by">Paid By</label>
                  <input id="pay-by" name="paid_by" [(ngModel)]="payForm.paid_by" placeholder="Guardian name" />
                </div>
                <div class="field">
                  <label for="pay-note">Note</label>
                  <input id="pay-note" name="note" [(ngModel)]="payForm.note" />
                </div>

                @if (isMpesaSelected()) {
                  <div class="mpesa-box span-2">
                    <div class="mpesa-head">
                      <strong>M-Pesa STK Push (Daraja)</strong>
                      <span class="badge" [class.badge-green]="mpesaConfig()?.enabled && mpesaConfig()?.has_credentials" [class.badge-muted]="!(mpesaConfig()?.enabled && mpesaConfig()?.has_credentials)">
                        {{ (mpesaConfig()?.enabled && mpesaConfig()?.has_credentials) ? 'Ready' : 'Keys not set' }}
                      </span>
                    </div>
                    <div class="mpesa-row">
                      <input type="tel" name="mpesa_phone" [(ngModel)]="mpesaPhone" placeholder="07XX or +2547XX" />
                      <button type="button" class="btn btn-secondary btn-sm" (click)="sendStkPush()" [disabled]="stkBusy()">
                        {{ stkBusy() ? 'Sending…' : 'Send STK Push' }}
                      </button>
                      @if (lastCheckoutId()) {
                        <button type="button" class="btn btn-secondary btn-sm" (click)="checkStkStatus()" [disabled]="stkBusy()">
                          Check Status
                        </button>
                      }
                    </div>
                    @if (stkMessage()) {
                      <p class="hint">{{ stkMessage() }}</p>
                    }
                  </div>
                }

                <div class="actions span-2">
                  <button type="submit" class="btn btn-primary" [disabled]="saving() || !payForm.learner_id">
                    {{ saving() ? 'Recording…' : 'Record Payment' }}
                  </button>
                </div>
              </form>
            </section>

            @if (activeReceipt(); as r) {
              <section class="card receipt-card print-area">
                <div class="receipt-banner">
                  <div>
                    <div class="r-school">{{ r.school_name }}</div>
                    <div class="r-sub">{{ r.school_address }} · {{ r.school_contact }}</div>
                  </div>
                  <div class="r-badges">
                    @if (r.demo_mode) {
                      <span class="sample-tag">SAMPLE DATA</span>
                    }
                    <span class="stamp" [class.stamp-paid]="r.stamp === 'PAID'" [class.stamp-void]="r.stamp === 'VOID'" [class.stamp-part]="r.stamp === 'PART PAID'">
                      {{ r.stamp }}
                    </span>
                  </div>
                </div>

                <div class="r-body">
                  <div class="r-meta">
                    <div><strong>{{ r.receipt_no }}</strong> · {{ r.payment_date }}</div>
                    <div>{{ r.term_name }}</div>
                    <div><strong>{{ r.learner_name }}</strong> ({{ r.class_code }})</div>
                    <div>{{ r.method_name }} @if (r.reference) { · Ref {{ r.reference }} }</div>
                  </div>

                  <table class="r-table">
                    <tr><td>Term fees billed</td><td class="num">{{ fmt(r.term_billed_minor, r) }}</td></tr>
                    <tr><td>Paid before this receipt</td><td class="num">{{ fmt(r.paid_before_minor, r) }}</td></tr>
                    <tr class="r-strong"><td>Amount paid now</td><td class="num">{{ fmt(r.amount_minor, r) }}</td></tr>
                    <tr class="r-strong">
                      <td>{{ r.credit_minor > 0 ? 'Credit balance' : 'Remaining balance' }}</td>
                      <td class="num">{{ fmt(r.credit_minor > 0 ? r.credit_minor : r.balance_after_minor, r) }}</td>
                    </tr>
                  </table>

                  @if (r.is_voided && r.void_reason) {
                    <div class="void-note">VOIDED: {{ r.void_reason }}</div>
                  }

                  <div class="r-actions no-print">
                    <button type="button" class="btn btn-secondary btn-sm" (click)="printReceipt()">Print</button>
                    <button type="button" class="btn btn-secondary btn-sm" (click)="saveReceiptPdf(r)">Save PDF</button>
                    @if (!r.is_voided) {
                      <button type="button" class="btn btn-danger btn-sm" (click)="openVoidDialog()">Void Payment</button>
                    }
                  </div>
                </div>
              </section>
            }
          </div>
        </div>
      }

      <dialog #overpayDialog class="modal-dialog">
        <h3>Confirm Overpayment</h3>
        <p>{{ overpayMessage() }}</p>
        <div class="dialog-actions">
          <button type="button" class="btn btn-secondary" (click)="overpayDialog.close()">Cancel</button>
          <button type="button" class="btn btn-primary" (click)="overpayDialog.close(); submitPayment(true)">Record as Credit</button>
        </div>
      </dialog>

      <dialog #voidDialog class="modal-dialog">
        <h3>Void Receipt {{ activeReceipt()?.receipt_no }}</h3>
        <p>Voiding keeps the receipt number in history and excludes it from paid totals. A reason is required.</p>
        <div class="field">
          <label for="void-reason">Reason for voiding</label>
          <input id="void-reason" [(ngModel)]="voidReason" placeholder="e.g. Duplicate entry or reversed M-Pesa transfer" required />
        </div>
        <div class="dialog-actions">
          <button type="button" class="btn btn-secondary" (click)="voidDialog.close()">Cancel</button>
          <button type="button" class="btn btn-danger" [disabled]="!voidReason.trim()" (click)="confirmVoid(voidDialog)">Void Receipt</button>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 1rem; }
    .page-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.4rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.7rem; font-size: 1rem; color: var(--plum-900); }
    .subtitle { margin: 0.15rem 0 0; color: var(--ink-500); font-size: 0.86rem; }
    .head-actions { display: flex; gap: 0.45rem; align-items: center; flex-wrap: wrap; }

    .kpi-row { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 0.75rem; }
    .kpi-card { background: #fff; border: 1px solid var(--border); border-radius: var(--radius-md); padding: 0.85rem 1rem; display: flex; flex-direction: column; gap: 0.18rem; }
    .kpi-label { font-size: 0.74rem; color: var(--ink-500); font-weight: 600; text-transform: uppercase; letter-spacing: 0.03em; }
    .kpi-val { font-size: 1.25rem; font-weight: 700; color: var(--plum-900); }
    .kpi-green { color: #1f7a3d; }
    .kpi-copper { color: var(--copper-600); }
    .kpi-red { color: #a61c1c; }
    .kpi-sub { font-size: 0.78rem; color: var(--ink-500); }

    .split-top { display: grid; grid-template-columns: 1.2fr 1fr; gap: 1rem; }
    .split-bottom { display: grid; grid-template-columns: 1.25fr 1fr; gap: 1rem; align-items: start; }
    .side-stack { display: flex; flex-direction: column; gap: 1rem; }
    .card-head { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; margin-bottom: 0.5rem; flex-wrap: wrap; }
    .filter-row { display: flex; gap: 0.4rem; align-items: center; }

    .table-wrap { max-height: 260px; overflow: auto; }
    .table-wrap.tall { max-height: 520px; }
    .data-table th, .data-table td { padding: 0.42rem 0.55rem; font-size: 0.82rem; }
    .row-selected { background: var(--plum-100); cursor: pointer; }
    .voided-row { opacity: 0.55; text-decoration: line-through; }
    .muted { color: var(--ink-500); font-weight: 400; }
    .small { font-size: 0.72rem; }
    .nowrap { white-space: nowrap; }
    .empty-note { color: var(--ink-500); font-size: 0.86rem; margin: 0.4rem 0; }

    .form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.65rem 0.85rem; }
    .span-2 { grid-column: 1 / -1; }
    .actions { display: flex; justify-content: flex-end; }
    .mpesa-box { background: var(--plum-50); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.6rem 0.75rem; display: flex; flex-direction: column; gap: 0.45rem; }
    .mpesa-head { display: flex; justify-content: space-between; align-items: center; font-size: 0.82rem; }
    .mpesa-row { display: flex; gap: 0.4rem; flex-wrap: wrap; }
    .mpesa-row input { flex: 1; min-width: 140px; }
    .hint { margin: 0; font-size: 0.76rem; color: var(--ink-500); }

    .receipt-card { padding: 0; overflow: hidden; }
    .receipt-banner { background: var(--plum-800); color: #fff; padding: 0.85rem 1rem; display: flex; justify-content: space-between; align-items: flex-start; gap: 0.5rem; }
    .r-school { font-weight: 700; font-size: 0.98rem; }
    .r-sub { font-size: 0.74rem; color: #e2d8eb; }
    .r-badges { display: flex; gap: 0.35rem; align-items: center; }
    .sample-tag { background: var(--copper-500); color: #fff; font-size: 0.66rem; font-weight: 700; padding: 0.15rem 0.4rem; border-radius: 999px; }
    .stamp { font-size: 0.74rem; font-weight: 800; padding: 0.2rem 0.55rem; border-radius: 4px; letter-spacing: 0.04em; }
    .stamp-paid { background: #dff4e5; color: #1f7a3d; }
    .stamp-part { background: #fde6cf; color: #9c4a19; }
    .stamp-void { background: #fadede; color: #a61c1c; }
    .r-body { padding: 0.9rem 1rem; display: flex; flex-direction: column; gap: 0.7rem; }
    .r-meta { font-size: 0.82rem; color: var(--ink-700); display: flex; flex-direction: column; gap: 0.15rem; }
    .r-table { width: 100%; border-collapse: collapse; font-size: 0.84rem; }
    .r-table td { padding: 0.3rem 0; border-bottom: 1px solid var(--border); }
    .r-strong td { font-weight: 700; color: var(--plum-900); }
    .void-note { background: #fadede; color: #a61c1c; padding: 0.45rem 0.65rem; border-radius: 4px; font-size: 0.8rem; font-weight: 600; }
    .r-actions { display: flex; gap: 0.45rem; justify-content: flex-end; flex-wrap: wrap; }

    .btn-xs { padding: 0.22rem 0.5rem; font-size: 0.75rem; }
    .btn-danger { background: #b42318; color: #fff; border: 1px solid #912018; }
    .modal-dialog { border: 1px solid var(--border); border-radius: var(--radius-md); padding: 1.15rem 1.25rem; max-width: 420px; width: 92vw; }
    .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 1rem; }

    @media (max-width: 1100px) {
      .kpi-row { grid-template-columns: repeat(2, minmax(0, 1fr)); }
      .split-top, .split-bottom { grid-template-columns: 1fr; }
    }
    @media print {
      .no-print, .page-head, .kpi-row, .split-top, .split-bottom > .card, .side-stack > .card:first-child { display: none !important; }
      .receipt-card { border: none; box-shadow: none; }
    }
  `,
})
export class FeesComponent implements OnInit {
  private readonly api = inject(TauriApiService);
  private readonly state = inject(AppStateService);

  @ViewChild('overpayDialog') overpayDialog?: ElementRef<HTMLDialogElement>;
  @ViewChild('voidDialog') voidDialog?: ElementRef<HTMLDialogElement>;

  readonly loading = signal(true);
  readonly saving = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);
  readonly board = signal<FeesBoardView | null>(null);
  readonly activeReceipt = signal<ReceiptView | null>(null);
  readonly mpesaConfig = signal<MpesaConfig | null>(null);

  readonly selectedTermId = signal<number | null>(null);
  readonly selectedClassId = signal<number | null>(null);
  readonly search = signal('');
  readonly overpayMessage = signal('');
  readonly stkBusy = signal(false);
  readonly stkMessage = signal('');
  readonly lastCheckoutId = signal('');

  voidReason = '';
  mpesaPhone = '';
  payForm = {
    learner_id: 0,
    amount_major: null as number | null,
    payment_date: '',
    pay_method_id: 0,
    reference: '',
    paid_by: '',
    note: '',
  };

  readonly isMpesaSelected = computed(() => {
    const b = this.board();
    if (!b) return false;
    const m = b.pay_methods.find((p) => p.id === this.payForm.pay_method_id);
    return !!m && m.name.toLowerCase().includes('m-pesa');
  });

  async ngOnInit(): Promise<void> {
    this.payForm.payment_date = this.state.clock()?.today || new Date().toISOString().slice(0, 10);
    await this.refresh();
    this.mpesaConfig.set(await this.api.mpesaConfigGet().catch(() => null));
  }

  async refresh(): Promise<void> {
    this.loading.set(true);
    this.error.set(null);
    try {
      const b = await this.api.feesBoardGet(
        this.selectedTermId(),
        this.selectedClassId(),
        this.search()
      );
      this.board.set(b);
      if (this.selectedTermId() == null) this.selectedTermId.set(b.term_id);
      if (!this.payForm.pay_method_id && b.pay_methods.length > 0) {
        this.payForm.pay_method_id = b.pay_methods[0].id;
      }
      if (!this.payForm.payment_date) {
        this.payForm.payment_date = b.as_of_date;
      }
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.loading.set(false);
    }
  }

  async onTermChange(termId: number): Promise<void> {
    this.selectedTermId.set(termId);
    this.selectedClassId.set(null);
    this.activeReceipt.set(null);
    await this.refresh();
  }

  async toggleClassFilter(classId: number | null): Promise<void> {
    this.selectedClassId.set(this.selectedClassId() === classId ? null : classId);
    await this.refresh();
  }

  async onSearchChange(val: string): Promise<void> {
    this.search.set(val);
    await this.refresh();
  }

  onLearnerSelected(learnerId: number): void {
    const l = this.board()?.learners_picker.find((x) => x.learner_id === learnerId);
    if (!l) return;
    this.payForm.amount_major = l.balance_minor > 0 ? l.balance_minor / 100 : null;
    this.payForm.paid_by = l.guardian_name || '';
    this.mpesaPhone = l.guardian_phone || '';
  }

  prefillPayment(row: LearnerFeeRow): void {
    this.payForm.learner_id = row.learner_id;
    this.onLearnerSelected(row.learner_id);
  }

  async submitPayment(confirmOverpayment: boolean): Promise<void> {
    const b = this.board();
    if (!b || !this.payForm.learner_id || !this.payForm.amount_major) return;

    this.saving.set(true);
    this.error.set(null);
    this.notice.set(null);
    try {
      const input: RecordPaymentInput = {
        learner_id: this.payForm.learner_id,
        term_id: b.term_id,
        payment_date: this.payForm.payment_date,
        amount_minor: Math.round(this.payForm.amount_major * 100),
        pay_method_id: this.payForm.pay_method_id,
        reference: this.payForm.reference,
        paid_by: this.payForm.paid_by,
        note: this.payForm.note,
        confirm_overpayment: confirmOverpayment,
      };
      const receipt = await this.api.paymentRecord(input);
      this.activeReceipt.set(receipt);
      this.payForm.reference = '';
      this.payForm.note = '';
      this.notice.set(`Receipt ${receipt.receipt_no} recorded.`);
      await this.refresh();
      await this.state.refreshShell();
    } catch (err) {
      const msg = extractError(err);
      if (msg.startsWith('OVERPAYMENT:')) {
        this.overpayMessage.set(msg.replace('OVERPAYMENT:', '').trim());
        this.overpayDialog?.nativeElement.showModal();
      } else {
        this.error.set(msg);
      }
    } finally {
      this.saving.set(false);
    }
  }

  async openReceipt(paymentId: number): Promise<void> {
    this.error.set(null);
    try {
      this.activeReceipt.set(await this.api.receiptGet(paymentId));
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  openVoidDialog(): void {
    this.voidReason = '';
    this.voidDialog?.nativeElement.showModal();
  }

  async confirmVoid(dialog: HTMLDialogElement): Promise<void> {
    const r = this.activeReceipt();
    if (!r || !this.voidReason.trim()) return;
    dialog.close();
    this.error.set(null);
    try {
      const updated = await this.api.paymentVoid(r.payment_id, this.voidReason.trim());
      this.activeReceipt.set(updated);
      this.notice.set(`Receipt ${updated.receipt_no} voided.`);
      await this.refresh();
      await this.state.refreshShell();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  printReceipt(): void {
    window.print();
  }

  async saveReceiptPdf(r: ReceiptView): Promise<void> {
    const dest = await this.api.savePdfFile(`${r.receipt_no} - ${r.learner_name}`);
    if (!dest) return;
    try {
      await this.api.receiptExportPdf(r.payment_id, dest);
      this.notice.set(`Saved PDF to ${dest}`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async exportSummary(format: 'csv' | 'xlsx'): Promise<void> {
    const b = this.board();
    if (!b) return;
    const dest = await this.api.saveExportFile(`Fees - ${b.term_name}`, format);
    if (!dest) return;
    try {
      const count = await this.api.exportFeesSummary(
        b.term_id,
        this.selectedClassId(),
        format,
        dest
      );
      this.notice.set(`Exported ${count} rows to ${dest}`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async sendStkPush(): Promise<void> {
    const l = this.board()?.learners_picker.find((x) => x.learner_id === this.payForm.learner_id);
    if (!l || !this.payForm.amount_major) {
      this.stkMessage.set('Select a learner and enter an amount first.');
      return;
    }
    this.stkBusy.set(true);
    this.stkMessage.set('');
    this.error.set(null);
    try {
      const prefix = this.mpesaConfig()?.account_ref_prefix || 'SKULLI';
      const resp = await this.api.mpesaStkPush({
        phone: this.mpesaPhone,
        amount_kes: Math.round(this.payForm.amount_major),
        account_ref: `${prefix}-${l.learner_no}`,
        description: 'School fees',
      });
      this.lastCheckoutId.set(resp.checkout_request_id);
      this.stkMessage.set(`${resp.customer_message} (sent to ${resp.phone_normalized})`);
    } catch (err) {
      this.stkMessage.set(extractError(err));
    } finally {
      this.stkBusy.set(false);
    }
  }

  async checkStkStatus(): Promise<void> {
    if (!this.lastCheckoutId()) return;
    this.stkBusy.set(true);
    try {
      const res = await this.api.mpesaStkQuery(this.lastCheckoutId());
      this.stkMessage.set(`Status (${res.result_code}): ${res.result_desc}`);
    } catch (err) {
      this.stkMessage.set(extractError(err));
    } finally {
      this.stkBusy.set(false);
    }
  }

  fmt(minor: number, receipt?: ReceiptView): string {
    const sym = receipt?.currency_symbol ?? this.board()?.currency_symbol ?? 'KES ';
    const dec = receipt?.currency_decimals ?? this.board()?.currency_decimals ?? 0;
    return `${sym}${(minor / 100).toLocaleString(undefined, {
      minimumFractionDigits: dec,
      maximumFractionDigits: dec,
    })}`;
  }
}
