import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {MoneyPipe} from '../../shared/pipes/money.pipe';
import {ApiService} from '../../core/services/api.service';
import {
  ClassDto,
  FeesOverviewDto,
  FeeSummaryDto,
  NextReceiptResponse,
  PaymentPlanDto,
  PayMethodDto,
  ReceiptTodayDto,
  RecordPaymentRequest,
  TermDto
} from '../../core/models';

@Component({
  selector: 'app-fees-receipts',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf, MoneyPipe],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Fees &amp; Receipts</h1>
      </div>

      <div class="card overview">
        <h2>Overview</h2>
        <div class="kpis">
          <div class="kpi"><div class="v">{{ overview?.billed_minor | money }}</div><div class="l">Billed</div></div>
          <div class="kpi"><div class="v">{{ overview?.paid_minor | money }}</div><div class="l">Paid</div></div>
          <div class="kpi"><div class="v">{{ overview?.balance_minor | money }}</div><div class="l">Balance</div></div>
          <div class="kpi"><div class="v" [class.bad]="overview?.overdue_learners! > 0">{{ overview?.overdue_learners }}</div><div class="l">Learners overdue</div></div>
          <div class="kpi"><div class="v" [class.bad]="overview?.overdue_amount_minor! > 0">{{ overview?.overdue_amount_minor | money }}</div><div class="l">Overdue amount</div></div>
        </div>
      </div>

      <div class="card filters">
        <div class="field" style="width:200px; display:inline-block; margin-right:14px;">
          <label>Term</label>
          <select [(ngModel)]="termId" (change)="loadAll()">
            <option value="">All terms</option>
            <option *ngFor="let t of terms" [value]="t.id">{{ t.year_name }} · {{ t.name }}</option>
          </select>
        </div>
        <div class="field" style="width:220px; display:inline-block; margin-right:14px;">
          <label>Class</label>
          <select [(ngModel)]="classId" (change)="loadAll()">
            <option value="">All classes</option>
            <option *ngFor="let c of classes" [value]="c.id">{{ c.label }} ({{ c.grade_name }}{{ c.stream ? c.stream : '' }})</option>
          </select>
        </div>
        <div class="meta" style="display:inline-block; align-self:end;">Receipt series: R-YYYY-0001</div>
      </div>

      <div class="card">
        <h2>Who owes what</h2>
        <table class="table">
          <thead>
            <tr><th>Learner</th><th>Class</th><th>Billed</th><th>Paid</th><th>Balance</th><th>Status</th><th>Plan next due</th><th></th></tr>
          </thead>
          <tbody>
            <tr *ngFor="let s of summaries; trackBy: trackLearner" [class.overdue]="s.overdue">
              <td>{{ s.first_name }} {{ s.last_name }} ({{ s.learner_no }})</td>
              <td>{{ s.class_label }}</td>
              <td>{{ s.billed_minor | money }}</td>
              <td>{{ s.paid_minor | money }}</td>
              <td class="bal" [class.bad]="s.balance_minor > 0">{{ s.balance_minor | money }}</td>
              <td><span class="pill" [class.bad]="s.overdue">{{ s.overdue ? 'Overdue' : (s.balance_minor < 0 ? 'Credit' : 'Paid') }}</span></td>
              <td>{{ s.plan_next_due || (s.has_plan ? '—' : '—') }}</td>
              <td><button class="btn small" (click)="recordForLearner(s)">Record payment</button></td>
            </tr>
          </tbody>
        </table>
        <div class="empty" *ngIf="summaries.length === 0">No fee data.</div>
      </div>

      <div class="card" style="margin-top:14px;">
        <h2>Record payment</h2>
        <div class="field" style="width:220px; display:inline-block; margin-right:12px;">
          <label>Learner</label>
          <select [(ngModel)]="payLearnerId" (change)="onLearnerSelect()">
            <option value="">-- learner --</option>
            <option *ngFor="let l of learners" [value]="l.id">{{ l.first_name }} {{ l.last_name }} ({{ l.learner_no }})</option>
          </select>
        </div>
        <div class="field" style="width:160px; display:inline-block; margin-right:12px;">
          <label>Term</label>
          <select [(ngModel)]="payTermId">
            <option value="">-- term --</option>
            <option *ngFor="let t of terms" [value]="t.id">{{ t.name }}</option>
          </select>
        </div>
        <div class="field" style="width:150px; display:inline-block; margin-right:12px;">
          <label>Receipt no</label>
          <input [(ngModel)]="receiptNo" placeholder="auto" />
        </div>
        <div class="field" style="width:130px; display:inline-block; margin-right:12px;">
          <label>Date</label>
          <input type="date" [(ngModel)]="payDate" />
        </div>
        <div class="field" style="width:140px; display:inline-block; margin-right:12px;">
          <label>Amount</label>
          <input type="number" [(ngModel)]="payAmount" min="0" step="1" />
        </div>
        <div class="field" style="width:150px; display:inline-block; margin-right:12px;">
          <label>Method</label>
          <select [(ngModel)]="payMethodId">
            <option value="">-- method --</option>
            <option *ngFor="let m of payMethods" [value]="m.id">{{ m.name }}</option>
          </select>
        </div>
        <div class="field" style="width:160px; display:inline-block; margin-right:12px;">
          <label>Paid by / reference</label>
          <input [(ngModel)]="payPaidBy" placeholder="e.g. Guard · MM-55001" />
        </div>
        <div class="field" style="width:200px; display:inline-block; margin-right:12px;">
          <label>Note</label>
          <input [(ngModel)]="payNote" />
        </div>
        <div class="actions" style="margin-top:8px;">
          <button class="btn" (click)="generateReceipt()">Generate receipt no.</button>
          <button class="btn" (click)="savePayment()">Record payment</button>
          <button class="btn ghost" (click)="clearPayment()">Clear</button>
        </div>
        <div class="error" *ngIf="payErr">{{ payErr }}</div>
        <div class="ok" *ngIf="payOk">{{ payOk }}</div>
      </div>

      <div class="card" style="margin-top:14px;">
        <h2>Payment plans</h2>
        <table class="table">
          <thead><tr><th>Learner</th><th>Term</th><th>Agreed on</th><th>Instalment</th><th>Next due</th><th>Note</th><th></th></tr></thead>
          <tbody>
            <tr *ngFor="let pl of plans; trackBy: trackPlan">
              <td>{{ pl.learner_name }}</td><td>{{ pl.term_name }}</td><td>{{ pl.agreed_on }}</td><td>{{ pl.instalment_minor | money }}</td><td>{{ pl.next_due }}</td><td>{{ pl.note || '—' }}</td><td><button class="btn small" (click)="deletePlan(pl.id)">Delete</button></td>
            </tr>
          </tbody>
        </table>
        <div class="empty" *ngIf="plans.length === 0">No payment plans.</div>
      </div>

      <div class="card" style="margin-top:14px;">
        <h2>Today's receipts</h2>
        <table class="table">
          <thead><tr><th>Receipt no</th><th>Learner</th><th>Amount</th><th>Date</th></tr></thead>
          <tbody>
            <tr *ngFor="let r of todayReceipts; trackBy: trackReceipt">
              <td>{{ r.receipt_no }}</td><td>{{ r.learner_name }}</td><td>{{ r.amount_minor | money }}</td><td>{{ r.date }}</td>
            </tr>
          </tbody>
        </table>
        <div class="empty" *ngIf="todayReceipts.length === 0">No receipts today.</div>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    h2 { font-size: 1.1rem; margin: 0 0 10px 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 4px; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .overview { margin-bottom: 10px; }
    .kpis { display: flex; gap: 14px; flex-wrap: wrap; }
    .kpi { background: #faf6f7; border: 1px solid #e8dede; border-radius: 8px; padding: 10px 14px; min-width: 130px; text-align: center; }
    .kpi .v { font-size: 1.4rem; font-weight: 800; color: #6b2a4a; }
    .kpi .v.bad { color: #b00020; }
    .kpi .l { font-size: 0.75rem; color: #6b5b63; }
    .filters { display: flex; gap: 14px; align-items: start; flex-wrap: wrap; margin-bottom: 10px; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    select, input { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .btn { padding: 8px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn.ghost { background: transparent; border: 1px solid #6b5b63; color: #6b5b63; }
    .btn:hover { filter: brightness(0.95); }
    .actions { display: flex; gap: 8px; }
    .meta { margin-left: auto; color: #6b5b63; font-size: 0.85rem; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 2px solid #6b2a4a; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    tr.overdue td { background: #fdecec; }
    .bal { font-weight: 700; }
    .bal.bad { color: #b00020; }
    .pill { padding: 2px 10px; border-radius: 12px; font-size: 0.8rem; font-weight: 700; border: 1px solid #d8ced3; }
    .pill.bad { background: #fdecec; color: #b00020; border-color: #b00020; }
    .empty { color: #6b5b63; margin-top: 10px; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
    .ok { color: #1e7a34; margin-top: 8px; font-size: 0.85rem; }
  `],
})
export class FeesReceiptsComponent implements OnInit {
  terms: TermDto[] = [];
  classes: ClassDto[] = [];
  learners: any[] = [];
  payMethods: PayMethodDto[] = [];

  termId: number | null = null;
  classId: number | null = null;

  overview: FeesOverviewDto | null = null;
  summaries: FeeSummaryDto[] = [];
  plans: PaymentPlanDto[] = [];
  todayReceipts: ReceiptTodayDto[] = [];

  payLearnerId: number | null = null;
  payTermId: number | null = null;
  receiptNo = '';
  payDate = '';
  payAmount: number | null = null;
  payMethodId: number | null = null;
  payPaidBy = '';
  payNote = '';
  payErr = '';
  payOk = '';

  constructor(private api: ApiService) {}

  async ngOnInit() {
    [this.terms, this.classes, this.learners, this.payMethods] = await Promise.all([
      this.api.listTerms(),
      this.api.listClasses(),
      this.api.listLearners().then((ls: any[]) => ls.filter((l: any) => !l.archived)),
      this.api.listPayMethods(),
    ]);
    const t = await this.api.listTerms();
    // set default term to current
    const cur = t.find((x: any) => true); // will set below via settings
    this.loadAll();
  }

  async loadAll() {
    [this.overview, this.summaries, this.plans, this.todayReceipts] = await Promise.all([
      this.api.feesOverview(this.termId ?? undefined, this.classId ?? undefined),
      this.api.feeSummary(this.termId ?? undefined, this.classId ?? undefined),
      this.api.listPaymentPlans(undefined, this.termId ?? undefined),
      this.api.receiptsToday(),
    ]);
  }

  async onLearnerSelect() {
    const l = this.learners.find((x: any) => x.id === this.payLearnerId);
    if (l) {
      // default term: learner's current term not easily known; leave blank
    }
  }

  async generateReceipt() {
    try {
      const res: NextReceiptResponse = await this.api.nextReceiptNo();
      this.receiptNo = res.receipt_no;
    } catch (e: any) {
      this.payErr = e?.message ?? 'Failed to generate receipt no.';
    }
  }

  async savePayment() {
    this.payErr = '';
    this.payOk = '';
    if (!this.payLearnerId || !this.payTermId || !this.payDate || !this.payAmount) {
      this.payErr = 'Learner, term, date and amount are required.';
      return;
    }
    const req: RecordPaymentRequest = {
      learner_id: this.payLearnerId,
      term_id: this.payTermId,
      receipt_no: this.receiptNo || null,
      date: this.payDate,
      amount_minor: Math.round(this.payAmount * 100),
      method_id: this.payMethodId ?? null,
      reference: null,
      paid_by: this.payPaidBy || null,
      note: this.payNote || null,
    };
    try {
      const res = await this.api.recordPayment(req);
      if (res.ok) {
        this.payOk = 'Payment recorded.';
        this.clearPayment();
        this.loadAll();
      } else {
        this.payErr = res.error ?? 'Failed';
      }
    } catch (e: any) {
      this.payErr = e?.message ?? 'Failed';
    }
  }

  clearPayment() {
    this.payLearnerId = null;
    this.payTermId = null;
    this.receiptNo = '';
    this.payDate = '';
    this.payAmount = null;
    this.payMethodId = null;
    this.payPaidBy = '';
    this.payNote = '';
  }

  async recordForLearner(s: FeeSummaryDto) {
    this.payLearnerId = s.learner_id;
    this.payAmount = Math.max(0, s.balance_minor) / 100;
  }

  trackLearner = (_: number, s: FeeSummaryDto) => s.learner_id;
  trackPlan = (_: number, p: PaymentPlanDto) => p.id;
  trackReceipt = (_: number, r: ReceiptTodayDto) => r.receipt_no;

  async deletePlan(id: number) {
    if (!confirm('Delete this payment plan?')) return;
    // no delete command in phase 5; mark handled via void conceptually
    alert('Delete plan not yet exposed; use DB directly.');
  }
}
