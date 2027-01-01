import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {Router} from '@angular/router';
import {ApiService} from '../../core/services/api.service';
import {LearnerDto, ReportCardDataDto, ReportCardPdfResponse, TermDto} from '../../core/models';

@Component({
  selector: 'app-report-cards',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Report Cards</h1>
      </div>

      <div class="card controls">
        <div class="field" style="width:260px; display:inline-block; margin-right:14px;">
          <label>Learner</label>
          <select [(ngModel)]="learnerId" (change)="loadCard()">
            <option value="">-- learner --</option>
            <option *ngFor="let l of learners" [value]="l.id">{{ l.first_name }} {{ l.last_name }} ({{ l.learner_no }})</option>
          </select>
        </div>
        <div class="field" style="width:200px; display:inline-block; margin-right:14px;">
          <label>Term</label>
          <select [(ngModel)]="termId" (change)="loadCard()">
            <option value="">-- term --</option>
            <option *ngFor="let t of terms" [value]="t.id">{{ t.year_name }} · {{ t.name }}</option>
          </select>
        </div>
        <div class="actions" style="display:inline-block; align-self:end;">
          <button class="btn" (click)="printCard()">Print</button>
          <button class="btn" (click)="generatePdf()">PDF</button>
          <button class="btn ghost" (click)="emailCard()">Email</button>
        </div>
        <div class="error" *ngIf="err">{{ err }}</div>
        <div class="ok" *ngIf="pdfOk">{{ pdfOk }}</div>
      </div>

      <div *ngIf="card" class="card preview">
        <div class="header">
          <div class="school">{{ schoolName() }}</div>
          <div class="title">{{ card.term_name }} Report Card</div>
        </div>
        <div class="learner-info">
          <div><strong>Name:</strong> {{ card.learner.first_name }} {{ card.learner.last_name }}</div>
          <div><strong>Learner No:</strong> {{ card.learner.learner_no }}</div>
          <div><strong>Class:</strong> {{ card.class_label }}</div>
          <div><strong>Position:</strong> {{ card.position ?? '—' }}&nbsp;&nbsp;<strong>Band:</strong> {{ card.band }}</div>
          <div><strong>Term average:</strong> {{ card.term_average ?? '—' }}</div>
          <div><strong>Attendance:</strong> {{ card.attendance_pct != null ? (card.attendance_pct*100).toFixed(0)+'%' : '—' }} ({{ card.attendance_taken }} taken)</div>
          <div><strong>Fees:</strong> {{ formatMoney(card.billed_minor) }} billed · {{ formatMoney(card.paid_minor) }} paid · {{ formatMoney(card.balance_minor) }} balance</div>
        </div>

        <div class="comments">
          <div class="comment">
            <strong>Teacher comment:</strong>
            <p>{{ card.teacher_comment || '—' }}</p>
            <textarea [(ngModel)]="editTeacher" rows="2" placeholder="Enter teacher comment"></textarea>
            <button class="btn small" (click)="saveComment('teacher')">Save</button>
          </div>
          <div class="comment">
            <strong>Principal comment:</strong>
            <p>{{ card.principal_comment || '—' }}</p>
            <textarea [(ngModel)]="editPrincipal" rows="2" placeholder="Enter principal comment"></textarea>
            <button class="btn small" (click)="saveComment('principal')">Save</button>
          </div>
        </div>

        <table class="table marks-table">
          <thead><tr><th>Subject</th><th>Mark</th><th>Band</th></tr></thead>
          <tbody>
            <tr *ngFor="let sm of card.subject_marks">
              <td>{{ sm.subject_name }}</td><td>{{ sm.mark }}</td><td>{{ sm.band }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <div *ngIf="!card && learnerId && termId" class="empty">No report card data yet.</div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .controls { display: flex; gap: 14px; align-items: start; flex-wrap: wrap; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    select { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .actions { display: flex; gap: 8px; align-self: end; }
    .btn { padding: 8px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn.ghost { background: transparent; border: 1px solid #6b5b63; color: #6b5b63; }
    .btn:hover { filter: brightness(0.95); }
    .meta { margin-left: auto; color: #b00020; font-weight: 700; font-size: 0.85rem; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
    .ok { color: #1e7a34; margin-top: 8px; font-size: 0.85rem; }
    .preview { border: 2px solid #6b2a4a; }
    .preview .header { border-bottom: 2px solid #6b2a4a; padding-bottom: 8px; margin-bottom: 14px; display: flex; justify-content: space-between; align-items: baseline; }
    .preview .school { font-weight: 800; color: #e07a5f; font-size: 1.3rem; letter-spacing: 1px; }
    .preview .title { font-size: 1.4rem; font-weight: 700; color: #2b1b2a; }
    .learner-info { margin-bottom: 14px; font-size: 0.9rem; color: #444; }
    .learner-info div { margin-bottom: 4px; }
    .comments { display: flex; gap: 14px; margin-bottom: 14px; }
    .comments .comment { flex: 1; border: 1px solid #e8dede; border-radius: 8px; padding: 10px; background: #faf6f7; }
    .comments .comment p { margin: 6px 0 8px 0; white-space: pre-wrap; }
    .comments textarea { width: 100%; margin-top: 4px; }
    .marks-table { width: 100%; border-collapse: collapse; margin-top: 10px; font-size: 0.9rem; }
    .marks-table th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 2px solid #6b2a4a; }
    .marks-table td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .empty { color: #6b5b63; margin-top: 16px; }
  `],
})
export class ReportCardsComponent implements OnInit {
  learners: LearnerDto[] = [];
  terms: TermDto[] = [];
  learnerId: number | null = null;
  termId: number | null = null;
  card: ReportCardDataDto | null = null;
  editTeacher = '';
  editPrincipal = '';
  err = '';
  pdfOk = '';

  constructor(private api: ApiService, private router: Router) {}

  async ngOnInit() {
    this.learners = await this.api.listLearners();
    this.terms = await this.api.listTerms();
  }

  async loadCard() {
    this.card = null;
    this.err = '';
    if (!this.learnerId || !this.termId) return;
    try {
      this.card = await this.api.reportCardData(this.learnerId, this.termId);
      this.editTeacher = this.card.teacher_comment ?? '';
      this.editPrincipal = this.card.principal_comment ?? '';
    } catch (e: any) {
      this.err = e?.message ?? 'Failed to load report card';
    }
  }

  schoolName() { return 'Alder Valley Academy'; }

  formatMoney(minor: number): string {
    const abs = Math.abs(minor) / 100;
    return '$' + abs.toFixed(0);
  }

  async saveComment(kind: 'teacher' | 'principal') {
    if (!this.learnerId || !this.termId || !this.card) return;
    const req = {
      id: undefined as number | undefined,
      learner_id: this.learnerId,
      term_id: this.termId,
      teacher_comment: kind === 'teacher' ? this.editTeacher : this.card.teacher_comment,
      principal_comment: kind === 'principal' ? this.editPrincipal : this.card.principal_comment,
    };
    try {
      const res = await this.api.upsertReportComment(req);
      if (res.ok) {
        this.card = await this.api.reportCardData(this.learnerId!, this.termId!);
        this.editTeacher = this.card.teacher_comment ?? '';
        this.editPrincipal = this.card.principal_comment ?? '';
      } else {
        alert(res.error ?? 'Failed');
      }
    } catch (e: any) {
      this.err = e?.message ?? 'Failed to save comment';
    }
  }

  async printCard() {
    window.print();
  }

  async generatePdf() {
    if (!this.learnerId || !this.termId) return;
    this.pdfOk = '';
    try {
      const res: ReportCardPdfResponse = await this.api.generateReportCardPdf({ learner_id: this.learnerId, term_id: this.termId });
      if (res.ok) {
        this.pdfOk = 'PDF saved to ' + res.path;
      } else {
        this.err = res.error ?? 'PDF failed';
      }
    } catch (e: any) {
      this.err = e?.message ?? 'PDF failed';
    }
  }

  async emailCard() {
    if (!this.learnerId || !this.termId) return;
    alert('Email delivery wired in Phase 6 (Communications).');
  }
}
