import { Component, OnInit, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { ActivatedRoute } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import { AdminLists, ClassListItem, ReportCardListItem, ReportCardView } from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-report-cards',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head no-print">
        <div>
          <h1>Report Cards</h1>
          <p class="subtitle">Preview, edit comments (auto-saves), print, export PDF, or export class summary as CSV/XLSX.</p>
        </div>
        <div class="toolbar">
          <select [(ngModel)]="classId" (change)="loadClass()" aria-label="Class">
            @for (c of classes(); track c.id) {
              <option [ngValue]="c.id">{{ c.code }}</option>
            }
          </select>
          <select [(ngModel)]="termId" (change)="loadClass()" aria-label="Term">
            @for (t of lists()?.terms || []; track t.id) {
              <option [ngValue]="t.id">{{ t.name }}</option>
            }
          </select>
          <button type="button" class="btn btn-secondary btn-sm" (click)="stepLearner(-1)">‹ Prev</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="stepLearner(1)">Next ›</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="printCard()">Print</button>
          <button type="button" class="btn btn-primary btn-sm" (click)="saveSinglePdf()">Save PDF</button>
          <button type="button" class="btn btn-copper btn-sm" (click)="saveClassPdfs()">Class PDFs…</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportSummary('csv')">CSV</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportSummary('xlsx')">XLSX</button>
        </div>
      </div>

      @if (error()) { <div class="banner banner-error no-print" role="alert">{{ error() }}</div> }
      @if (notice()) { <div class="banner banner-success no-print" role="status">{{ notice() }}</div> }

      <div class="rc-layout">
        <aside class="card list-pane no-print">
          <h2>Learners ({{ learners().length }})</h2>
          <div class="table-wrapper list-scroll" tabindex="0" role="region" aria-label="Class learners">
            <table class="data-table">
              <thead><tr><th>Learner</th><th class="num">Avg</th><th class="num">Pos.</th></tr></thead>
              <tbody>
                @for (l of learners(); track l.learner_id) {
                  <tr class="click-row" [class.selected]="learnerId() === l.learner_id" (click)="selectLearner(l.learner_id)">
                    <th>{{ l.full_name }}</th>
                    <td class="num">{{ l.term_average !== null ? l.term_average.toFixed(1) : '-' }}</td>
                    <td class="num">{{ l.position ?? '-' }}</td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
        </aside>

        <article class="card sheet" [class.watermark]="rc()?.demo_mode">
          @if (rc(); as r) {
            <header class="rc-banner">
              <div class="rc-brand">
                @if (state.logoDataUrl(); as logo) {
                  <img [src]="logo" alt="School logo" class="rc-logo" />
                }
                <div>
                  <h2>{{ r.school_name.toUpperCase() }}</h2>
                  <p>{{ r.school_address }} · {{ r.school_contact }}</p>
                  <p class="rc-term">{{ r.term_name.toUpperCase() }} REPORT · {{ r.year_label }}</p>
                </div>
              </div>
              @if (r.demo_mode) {
                <span class="sample-tag">SAMPLE DATA</span>
              }
            </header>

            <section class="rc-learner">
              <div>
                <h3>{{ r.full_name }}</h3>
                <p>{{ r.class_label }} · Class teacher: {{ r.teacher_name }} · Learner No: {{ r.learner_no }}</p>
                <p class="hint">Guardian: {{ r.guardian_name }} · {{ r.guardian_phone }} · {{ r.guardian_email }}</p>
              </div>
              @if (r.position !== null) {
                <div class="pos-box">
                  <span>POSITION</span>
                  <strong>{{ r.position }} of {{ r.class_size }}</strong>
                </div>
              }
            </section>

            <table class="data-table rc-table">
              <thead>
                <tr>
                  <th>Subject</th>
                  <th class="num">Mark</th>
                  <th>Grade</th>
                  <th class="num">Class avg</th>
                  <th class="num">{{ r.prev_term_name ? 'vs ' + r.prev_term_name : 'vs Prev' }}</th>
                </tr>
              </thead>
              <tbody>
                @for (s of r.subjects; track s.subject_id) {
                  <tr>
                    <th>{{ s.subject_name }}</th>
                    <td class="num"><strong>{{ s.mark ?? '-' }}</strong></td>
                    <td>@if (s.grade_band) { <span class="badge badge-plum">{{ s.grade_band }}</span> } @else { - }</td>
                    <td class="num">{{ s.class_average !== null ? s.class_average.toFixed(1) : '-' }}</td>
                    <td class="num">
                      @if (s.change !== null) {
                        {{ s.change > 0 ? '▲ ' + s.change : (s.change < 0 ? '▼ ' + Math.abs(s.change) : '=') }}
                      } @else { - }
                    </td>
                  </tr>
                }
              </tbody>
            </table>

            <section class="rc-kpis">
              <div class="rc-kpi">
                <span>TERM AVERAGE</span>
                <strong>{{ r.term_average !== null ? r.term_average.toFixed(1) + '%' : '-' }}</strong>
                @if (r.prev_term_average !== null) {
                  <small>{{ r.prev_term_name }}: {{ r.prev_term_average.toFixed(1) }}%</small>
                }
              </div>
              <div class="rc-kpi">
                <span>ATTENDANCE</span>
                <strong>{{ r.days_present }} / {{ r.registers_taken }} days</strong>
                @if (r.attendance_pct !== null) {
                  <small>{{ (r.attendance_pct * 100).toFixed(1) }}% · {{ r.days_absent }} absent · {{ r.days_late }} late</small>
                }
              </div>
              <div class="rc-kpi">
                <span>FEES</span>
                <strong>{{ !r.use_fees ? 'N/A' : (r.balance_minor <= 0 ? 'Paid' : formatMoney(r.balance_minor, r.currency_symbol, r.currency_decimals)) }}</strong>
                @if (r.use_fees && r.billed_minor > 0) {
                  <small>{{ r.term_name }} billed {{ formatMoney(r.billed_minor, r.currency_symbol, r.currency_decimals) }}</small>
                }
              </div>
            </section>

            <section class="comments">
              <div class="field">
                <label for="tc">Class teacher's comment</label>
                <textarea id="tc" rows="2" [(ngModel)]="teacherComment" (blur)="saveComments()"></textarea>
              </div>
              <div class="field">
                <label for="pc">Principal's comment</label>
                <textarea id="pc" rows="2" [(ngModel)]="principalComment" (blur)="saveComments()"></textarea>
              </div>
              @if (commentSaved()) { <span class="hint saved-txt">Comments saved</span> }
            </section>

            <footer class="sigs">
              <div><div class="sig-line"></div><span>Class teacher</span></div>
              <div><div class="sig-line"></div><span>Principal</span></div>
              <div><div class="sig-line"></div><span>Date: {{ r.as_of_date }}</span></div>
            </footer>
          } @else {
            <p class="hint">Select a learner to view their report card.</p>
          }
        </article>
      </div>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 0.85rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    .subtitle { margin: 0.1rem 0 0; font-size: 0.84rem; color: var(--ink-500); }
    .toolbar { display: flex; gap: 0.35rem; flex-wrap: wrap; align-items: center; }
    .toolbar select { min-height: 30px; padding: 0.2rem 0.45rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); }
    .rc-layout { display: grid; grid-template-columns: 260px 1fr; gap: 0.9rem; align-items: start; }
    .list-pane h2 { margin: 0 0 0.5rem; font-size: 0.95rem; color: var(--plum-900); }
    .list-scroll { max-height: 70vh; }
    .click-row { cursor: pointer; }
    .click-row.selected { background: var(--plum-100); }
    .sheet { display: flex; flex-direction: column; gap: 0.9rem; padding: 0; overflow: hidden; max-width: 820px; }
    .rc-banner { background: var(--plum-800); color: #fff; padding: 1rem 1.25rem; display: flex; justify-content: space-between; align-items: flex-start; }
    .rc-brand { display: flex; gap: 0.75rem; align-items: center; }
    .rc-logo { width: 46px; height: 46px; object-fit: contain; background: #fff; border-radius: 6px; padding: 2px; }
    .rc-banner h2 { margin: 0; font-size: 1.2rem; }
    .rc-banner p { margin: 0.1rem 0 0; font-size: 0.8rem; color: #ddd2e6; }
    .rc-term { color: var(--copper-300) !important; font-weight: 700; }
    .sample-tag { background: var(--copper-500); color: #fff; padding: 0.18rem 0.55rem; border-radius: 999px; font-size: 0.7rem; font-weight: 800; }
    .rc-learner { display: flex; justify-content: space-between; align-items: center; padding: 0 1.25rem; }
    .rc-learner h3 { margin: 0; font-size: 1.25rem; color: var(--plum-900); }
    .rc-learner p { margin: 0.15rem 0 0; font-size: 0.85rem; }
    .pos-box { background: var(--copper-100); color: var(--copper-600); border-radius: 8px; padding: 0.45rem 0.85rem; text-align: center; display: flex; flex-direction: column; }
    .pos-box span { font-size: 0.65rem; font-weight: 800; }
    .pos-box strong { font-size: 1.05rem; }
    .rc-table { margin: 0 1.25rem; width: calc(100% - 2.5rem); }
    .rc-kpis { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.75rem; padding: 0 1.25rem; }
    .rc-kpi { background: var(--plum-50); border: 1px solid var(--border); border-radius: 8px; padding: 0.6rem 0.8rem; display: flex; flex-direction: column; }
    .rc-kpi span { font-size: 0.7rem; font-weight: 700; color: var(--ink-500); }
    .rc-kpi strong { font-size: 1.15rem; color: var(--plum-900); }
    .rc-kpi small { font-size: 0.74rem; color: var(--ink-600); }
    .comments { padding: 0 1.25rem; display: flex; flex-direction: column; gap: 0.6rem; }
    .saved-txt { color: var(--green-700); font-weight: 600; }
    .sigs { display: grid; grid-template-columns: repeat(3, 1fr); gap: 1.5rem; padding: 0.8rem 1.25rem 1.25rem; font-size: 0.8rem; color: var(--ink-500); }
    .sig-line { border-bottom: 1px solid #998ca3; height: 22px; margin-bottom: 0.25rem; }
    .hint { margin: 0; font-size: 0.78rem; color: var(--ink-500); }

    @media print {
      .no-print { display: none !important; }
      .rc-layout { grid-template-columns: 1fr; }
      .sheet { box-shadow: none; border: 0; max-width: none; }
    }
  `,
})
export class ReportCardsComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly route = inject(ActivatedRoute);
  readonly Math = Math;

  readonly classes = signal<ClassListItem[]>([]);
  readonly lists = signal<AdminLists | null>(null);
  readonly learners = signal<ReportCardListItem[]>([]);
  readonly learnerId = signal<number | null>(null);
  readonly rc = signal<ReportCardView | null>(null);
  readonly commentSaved = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);

  classId = 0;
  termId = 0;
  teacherComment = '';
  principalComment = '';

  async ngOnInit(): Promise<void> {
    try {
      const [classes, lists, settings] = await Promise.all([
        this.api.classesList(),
        this.api.adminListsGet(),
        this.api.settingsGetAll(),
      ]);
      this.classes.set(classes);
      this.lists.set(lists);
      const qClass = Number(this.route.snapshot.queryParamMap.get('classId'));
      const qTerm = Number(this.route.snapshot.queryParamMap.get('termId'));
      const qLearner = Number(this.route.snapshot.queryParamMap.get('learnerId'));
      this.classId = qClass || classes[0]?.id || 0;
      this.termId = qTerm || Number(settings['current_term_id']) || lists.terms[lists.terms.length - 1]?.id || 0;
      await this.loadClass(qLearner || null);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadClass(preferLearnerId: number | null = null): Promise<void> {
    if (!this.classId || !this.termId) return;
    try {
      const list = await this.api.reportCardsClassList(this.classId, this.termId);
      this.learners.set(list);
      const nextId =
        preferLearnerId && list.some((l) => l.learner_id === preferLearnerId)
          ? preferLearnerId
          : list[0]?.learner_id ?? null;
      if (nextId) await this.selectLearner(nextId);
      else this.rc.set(null);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async selectLearner(id: number): Promise<void> {
    this.learnerId.set(id);
    this.commentSaved.set(false);
    try {
      const card = await this.api.reportCardGet(id, this.termId);
      this.rc.set(card);
      this.teacherComment = card.teacher_comment;
      this.principalComment = card.principal_comment;
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async stepLearner(dir: -1 | 1): Promise<void> {
    const list = this.learners();
    const idx = list.findIndex((l) => l.learner_id === this.learnerId());
    if (idx < 0) return;
    const next = list[idx + dir];
    if (next) await this.selectLearner(next.learner_id);
  }

  async saveComments(): Promise<void> {
    const id = this.learnerId();
    if (!id) return;
    try {
      await this.api.reportCommentSave(id, this.termId, this.teacherComment, this.principalComment);
      this.commentSaved.set(true);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  printCard(): void {
    window.print();
  }

  async saveSinglePdf(): Promise<void> {
    const r = this.rc();
    if (!r) return;
    const dest = await this.api.savePdfFile(`${r.class_code} ${r.term_name} - ${r.full_name}`);
    if (!dest) return;
    try {
      await this.api.reportCardExportPdf(r.learner_id, r.term_id, dest);
      this.notice.set(`Saved PDF to ${dest}.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async saveClassPdfs(): Promise<void> {
    const dir = await this.api.pickFolder('Select folder for class report card PDFs');
    if (!dir) return;
    try {
      const paths = await this.api.reportCardsExportClassPdf(this.classId, this.termId, dir);
      this.notice.set(`Saved ${paths.length} PDF report cards to ${dir}.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async exportSummary(format: 'csv' | 'xlsx'): Promise<void> {
    const dest = await this.api.saveExportFile('skulli-report-cards', format);
    if (!dest) return;
    try {
      const n = await this.api.exportReportCardsSummary(this.classId, this.termId, format, dest);
      this.notice.set(`Exported ${n} rows to ${dest}.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  formatMoney(minor: number, sym: string, dec: number): string {
    return `${sym}${(minor / 100).toLocaleString(undefined, {
      minimumFractionDigits: dec,
      maximumFractionDigits: dec,
    })}`;
  }
}
