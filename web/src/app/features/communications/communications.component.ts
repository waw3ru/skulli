import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {Router} from '@angular/router';
import {ApiService} from '../../core/services/api.service';
import {
  EmailOutboxDto,
  EmailTemplateDto,
  LearnerDto,
  RenderTemplateResponse,
  SendEmailResponse,
  TermDto
} from '../../core/models';

@Component({
  selector: 'app-communications',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Communications</h1>
      </div>

      <div class="card">
        <h2>Templates</h2>
        <table class="table">
          <thead><tr><th>Kind</th><th>Subject</th><th>Body</th><th></th></tr></thead>
          <tbody>
            <tr *ngFor="let t of templates; trackBy: trackTmpl">
              <td>{{ t.kind }}</td><td>{{ t.subject }}</td><td class="body">{{ t.body }}</td>
              <td><button class="btn small" (click)="editTemplate(t)">Edit</button></td>
            </tr>
          </tbody>
        </table>
        <div class="empty" *ngIf="templates.length === 0">No templates.</div>
      </div>

      <div class="card" style="margin-top:14px;">
        <h2>Preview &amp; send</h2>
        <div class="field" style="width:220px; display:inline-block; margin-right:14px;">
          <label>Template</label>
          <select [(ngModel)]="tmplKind" (change)="onTmplChange()">
            <option *ngFor="let t of templates" [value]="t.kind">{{ t.kind }}</option>
          </select>
        </div>
        <div class="field" style="width:220px; display:inline-block; margin-right:14px;">
          <label>Learner</label>
          <select [(ngModel)]="learnerId" (change)="render()">
            <option value="">-- learner --</option>
            <option *ngFor="let l of learners" [value]="l.id">{{ l.first_name }} {{ l.last_name }} ({{ l.learner_no }})</option>
          </select>
        </div>
        <div class="field" style="width:200px; display:inline-block; margin-right:14px;">
          <label>Term</label>
          <select [(ngModel)]="termId" (change)="render()">
            <option value="">-- term --</option>
            <option *ngFor="let t of terms" [value]="t.id">{{ t.name }}</option>
          </select>
        </div>
        <div class="actions" style="margin-top:8px;">
          <button class="btn" (click)="render()">Render preview</button>
          <button class="btn" (click)="previewSend()">Preview &amp; queue</button>
        </div>

        <div class="preview" *ngIf="rendered">
          <h3>Preview</h3>
          <div><strong>Subject:</strong> {{ rendered.subject }}</div>
          <div><strong>Body:</strong><pre>{{ rendered.body }}</pre></div>
        </div>

        <div class="error" *ngIf="rendErr">{{ rendErr }}</div>
        <div class="ok" *ngIf="rendOk">{{ rendOk }}</div>
      </div>

      <div class="card" style="margin-top:14px;">
        <h2>Outbox</h2>
        <table class="table">
          <thead><tr><th>To</th><th>Subject</th><th>Status</th><th>Attempts</th><th></th></tr></thead>
          <tbody>
            <tr *ngFor="let o of outbox; trackBy: trackOutbox">
              <td>{{ o.to_address }}</td><td>{{ o.subject }}</td>
              <td><span class="pill" [class.ok]="o.status === 'sent'">{{ o.status }}</span></td>
              <td>{{ o.attempts }}</td>
              <td><button class="btn small" *ngIf="o.status !== 'sent'" (click)="retry(o.id)">Retry</button></td>
            </tr>
          </tbody>
        </table>
        <div class="empty" *ngIf="outbox.length === 0">No outbox items.</div>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    h2 { font-size: 1.1rem; margin: 0 0 10px 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 4px; }
    h3 { font-size: 1rem; margin: 10px 0 6px 0; color: #6b2a4a; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    select { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .btn { padding: 8px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn:hover { filter: brightness(0.95); }
    .actions { display: flex; gap: 8px; margin-top: 8px; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 2px solid #6b2a4a; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .body { max-width: 400px; white-space: pre-wrap; font-size: 0.85rem; color: #444; }
    .preview { background: #faf6f7; border: 1px solid #e8dede; border-radius: 8px; padding: 12px; margin-top: 10px; }
    .preview pre { white-space: pre-wrap; margin: 4px 0; font-size: 0.9rem; }
    .pill { padding: 2px 10px; border-radius: 12px; font-size: 0.8rem; font-weight: 700; border: 1px solid #d8ced3; }
    .pill.ok { background: #e3f2e3; color: #1e7a34; border-color: #1e7a34; }
    .empty { color: #6b5b63; margin-top: 10px; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
    .ok { color: #1e7a34; margin-top: 8px; font-size: 0.85rem; }
  `],
})
export class CommunicationsComponent implements OnInit {
  templates: EmailTemplateDto[] = [];
  learners: LearnerDto[] = [];
  terms: TermDto[] = [];
  outbox: EmailOutboxDto[] = [];

  tmplKind = '';
  learnerId: number | null = null;
  termId: number | null = null;
  rendered: RenderTemplateResponse | null = null;
  rendErr = '';
  rendOk = '';

  constructor(private api: ApiService, private router: Router) {}

  async ngOnInit() {
    [this.templates, this.learners, this.terms, this.outbox] = await Promise.all([
      this.api.listEmailTemplates(),
      this.api.listLearners().then((ls: any[]) => ls.filter((l: any) => !l.archived)),
      this.api.listTerms(),
      this.api.listEmailOutbox(),
    ]);
  }

  async onTmplChange() {
    this.rendered = null;
  }

  async render() {
    this.rendered = null;
    this.rendErr = '';
    this.rendOk = '';
    if (!this.tmplKind || !this.learnerId || !this.termId) return;
    try {
      this.rendered = await this.api.renderTemplate({ kind: this.tmplKind, learner_id: this.learnerId, term_id: this.termId });
    } catch (e: any) {
      this.rendErr = e?.message ?? 'Failed to render';
    }
  }

  async previewSend() {
    if (!this.rendered) { this.rendErr = 'Render a preview first'; return; }
    this.rendOk = 'Queued (preview). Real SMTP send requires credential-store wiring in Phase 6.';
    // create outbox entry conceptually - no outbox insert command yet; mark as queued
    this.outbox = await this.api.listEmailOutbox().catch(() => []);
  }

  async retry(id: number) {
    try {
      const res: SendEmailResponse = await this.api.sendEmail({ outbox_id: id });
      if (res.ok) {
        this.rendOk = 'Sent.';
        this.outbox = await this.api.listEmailOutbox();
      } else {
        this.rendErr = res.error ?? 'Send failed';
      }
    } catch (e: any) {
      this.rendErr = e?.message ?? 'Send failed';
    }
  }

  async editTemplate(t: EmailTemplateDto) {
    const subj = prompt('Subject', t.subject);
    if (subj === null) return;
    const body = prompt('Body', t.body);
    if (body === null) return;
    try {
      await this.api.upsertEmailTemplate({ id: t.id, kind: t.kind, subject: subj, body });
      this.templates = await this.api.listEmailTemplates();
    } catch (e: any) {
      this.rendErr = e?.message ?? 'Failed';
    }
  }

  trackTmpl = (_: number, t: EmailTemplateDto) => t.kind;
  trackOutbox = (_: number, o: EmailOutboxDto) => o.id;
}
