import { Component, OnInit, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Router } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import {
  AdminLists,
  AssessmentEditItem,
  ClassListItem,
  GradebookAssessmentsView,
  GradebookTermMarksView,
  ReportCardView,
} from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-gradebook',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>{{ viewMode() === 'marks' ? 'Class Gradebook' : 'Assessments' }}</h1>
          <p class="subtitle">Weighted term marks, keyboard/Excel-paste entry grid, and single-class or grade-wide assessment setup.</p>
        </div>
        <div class="toolbar">
          <select [(ngModel)]="classId" (change)="reload()" aria-label="Class">
            @for (c of classes(); track c.id) {
              <option [ngValue]="c.id">{{ c.code }}</option>
            }
          </select>
          <select [(ngModel)]="termId" (change)="reload()" aria-label="Term">
            @for (t of lists()?.terms || []; track t.id) {
              <option [ngValue]="t.id">{{ t.name }}</option>
            }
          </select>
          @if (viewMode() === 'assess') {
            <select [(ngModel)]="subjectId" (change)="reload()" aria-label="Subject">
              @for (s of lists()?.subjects || []; track s.id) {
                <option [ngValue]="s.id">{{ s.name }}</option>
              }
            </select>
          }
          <div class="seg">
            <button type="button" [class.active]="viewMode() === 'marks'" (click)="setMode('marks')">Term Marks</button>
            <button type="button" [class.active]="viewMode() === 'assess'" (click)="setMode('assess')">Assessments</button>
          </div>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportActive('csv')">CSV</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportActive('xlsx')">XLSX</button>
        </div>
      </div>

      @if (error()) { <div class="banner banner-error" role="alert">{{ error() }}</div> }
      @if (notice()) { <div class="banner banner-success" role="status">{{ notice() }}</div> }

      @if (viewMode() === 'marks') {
        <div class="gb-layout">
          <section class="card">
            @if (termMarks(); as tm) {
              <div class="table-wrapper grid-scroll" tabindex="0" role="region" aria-label="Term marks matrix">
                <table class="data-table">
                  <thead>
                    <tr>
                      <th>#</th>
                      <th>Learner</th>
                      @for (s of tm.subjects; track s.id) {
                        <th class="num">{{ s.short_label || s.name }}</th>
                      }
                      <th class="num">Avg</th>
                      <th class="num">vs Prev</th>
                      <th class="num">Pos.</th>
                      <th class="num">Att.</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (r of tm.rows; track r.learner_id; let i = $index) {
                      <tr class="click-row" [class.selected]="previewLearnerId() === r.learner_id" (click)="loadPreview(r.learner_id)">
                        <td>{{ i + 1 }}</td>
                        <th>{{ r.first_name }}</th>
                        @for (m of r.subject_marks; track $index) {
                          <td class="num">{{ m !== null ? m : '-' }}</td>
                        }
                        <td class="num"><strong>{{ r.term_average !== null ? r.term_average.toFixed(1) : '-' }}</strong></td>
                        <td class="num" [class.pos]="(r.avg_change ?? 0) > 0" [class.neg]="(r.avg_change ?? 0) < 0">
                          {{ r.avg_change !== null ? (r.avg_change > 0 ? '▲' : '▼') + Math.abs(r.avg_change).toFixed(1) : '-' }}
                        </td>
                        <td class="num">{{ r.position ?? '-' }}</td>
                        <td class="num">{{ r.attendance_pct !== null ? (r.attendance_pct * 100).toFixed(0) + '%' : '-' }}</td>
                        <td><button type="button" class="link-btn" (click)="openReport(r.learner_id); $event.stopPropagation()">view</button></td>
                      </tr>
                    }
                    <tr class="avg-row">
                      <td></td>
                      <th>Class average</th>
                      @for (ca of tm.subject_class_averages; track $index) {
                        <td class="num">{{ ca !== null ? ca.toFixed(1) : '-' }}</td>
                      }
                      <td class="num">{{ tm.class_term_average !== null ? tm.class_term_average.toFixed(1) : '-' }}</td>
                      <td></td>
                      <td></td>
                      <td class="num">{{ tm.class_attendance_pct !== null ? (tm.class_attendance_pct * 100).toFixed(0) + '%' : '-' }}</td>
                      <td></td>
                    </tr>
                  </tbody>
                </table>
              </div>
            }
          </section>

          <aside class="card preview-card">
            @if (previewRc(); as rc) {
              <div class="pv-head">
                <span class="eyebrow">{{ rc.term_name }} PREVIEW</span>
                <h2>{{ rc.full_name }}</h2>
                <p class="hint">{{ rc.class_label }} · Pos. {{ rc.position ?? '-' }} of {{ rc.class_size }}</p>
              </div>
              <div class="pv-list">
                @for (s of rc.subjects; track s.subject_id) {
                  <div class="pv-row">
                    <span>{{ s.subject_name }}</span>
                    <strong>{{ s.mark ?? '-' }}</strong>
                    <span class="badge badge-plum">{{ s.grade_band || '-' }}</span>
                  </div>
                }
              </div>
              <div class="pv-kpis">
                <div><span>AVG</span><strong>{{ rc.term_average !== null ? rc.term_average.toFixed(1) + '%' : '-' }}</strong></div>
                <div><span>ATT</span><strong>{{ rc.days_present }}/{{ rc.registers_taken }}</strong></div>
              </div>
              <button type="button" class="btn btn-primary btn-sm" (click)="openReport(rc.learner_id)">Open Report Card</button>
            } @else {
              <p class="hint">Click a learner row to preview their report card.</p>
            }
          </aside>
        </div>
      } @else {
        <div class="gb-layout">
          <section class="card">
            <div class="sec-head">
              <div>
                @if (assessView(); as av) {
                  <h2>{{ av.subject_name }} · {{ av.class_label }} · {{ av.term_name }}</h2>
                  @if (av.weight_warning) {
                    <span class="badge badge-copper">Weights sum to {{ av.weight_total }}% (should be 100%)</span>
                  }
                }
              </div>
              <div class="head-btns">
                @if (canSetupTerm()) {
                  <button type="button" class="btn btn-secondary btn-sm" (click)="setupTerm()">Set Up Term</button>
                }
                <button type="button" class="btn btn-primary btn-sm" [disabled]="savingMarks() || !dirtyMarks()" (click)="saveMarks()">
                  {{ savingMarks() ? 'Saving…' : 'Save Marks' }}
                </button>
              </div>
            </div>

            @if (assessView(); as av) {
              @if (!av.assessments.length) {
                <p class="hint">No assessments yet for {{ av.subject_name }} in {{ av.term_name }}. Add them on the right or click <strong>Set Up Term</strong>.</p>
              } @else {
                <div class="table-wrapper grid-scroll" tabindex="0" role="region" aria-label="Assessment marks entry grid">
                  <table class="data-table">
                    <thead>
                      <tr>
                        <th>#</th>
                        <th>Learner</th>
                        @for (a of av.assessments; track a.id) {
                          <th class="num">{{ a.name }}<br /><small>{{ a.weight }}% /{{ a.out_of }}</small></th>
                        }
                        <th class="num">Term Mark</th>
                        <th>Grade</th>
                        <th class="num">Pos.</th>
                      </tr>
                    </thead>
                    <tbody>
                      @for (r of av.rows; track r.learner_id; let ri = $index) {
                        <tr>
                          <td>{{ ri + 1 }}</td>
                          <th>{{ r.first_name }}</th>
                          @for (a of av.assessments; track a.id; let ci = $index) {
                            <td class="num">
                              <input
                                type="number"
                                class="mark-input"
                                [attr.data-r]="ri"
                                [attr.data-c]="ci"
                                [min]="0"
                                [max]="a.out_of"
                                [ngModel]="scoreGrid()[ri]?.[ci]"
                                (ngModelChange)="setScore(ri, ci, $event)"
                                (keydown)="onGridKey($event, ri, ci, av.rows.length, av.assessments.length)"
                                (paste)="onGridPaste($event, ri, ci, av.rows.length, av.assessments.length)"
                              />
                            </td>
                          }
                          <td class="num"><strong>{{ r.term_mark ?? '-' }}</strong></td>
                          <td>@if (r.grade_band) { <span class="badge badge-plum">{{ r.grade_band }}</span> }</td>
                          <td class="num">{{ r.position ?? '-' }}</td>
                        </tr>
                      }
                    </tbody>
                  </table>
                </div>
                <p class="hint mt">Tip: Use arrow keys / Enter to move between cells, or paste directly from Excel.</p>
              }
            }
          </section>

          <aside class="card edit-panel">
            <h2>Edit Assessments</h2>
            <div class="edit-list">
              @for (item of editItems(); track $index) {
                <div class="edit-row">
                  <input [(ngModel)]="item.name" placeholder="Name" aria-label="Assessment name" />
                  <input type="number" [(ngModel)]="item.weight" placeholder="%" aria-label="Weight" />
                  <input type="number" [(ngModel)]="item.out_of" placeholder="Out of" aria-label="Out of" />
                  <button type="button" class="icon-btn" (click)="removeEditItem($index)" aria-label="Remove">×</button>
                </div>
              }
            </div>
            <button type="button" class="btn btn-secondary btn-sm" (click)="addEditItem()">+ Add Assessment</button>

            <div class="field mt">
              <label for="apply-to">Apply changes to</label>
              <select id="apply-to" [(ngModel)]="applyToGrade">
                <option [ngValue]="false">This class only</option>
                <option [ngValue]="true">Every class in the grade</option>
              </select>
            </div>
            <p class="hint">Total weight: <strong>{{ editWeightTotal() }}%</strong></p>
            <button type="button" class="btn btn-copper btn-sm" (click)="saveAssessments()">Save Assessments</button>
          </aside>
        </div>
      }
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 0.85rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.45rem; font-size: 1rem; color: var(--plum-900); }
    .subtitle { margin: 0.1rem 0 0; font-size: 0.84rem; color: var(--ink-500); }
    .toolbar { display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; }
    .toolbar select { min-height: 30px; padding: 0.2rem 0.45rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); }
    .seg { display: inline-flex; border: 1px solid var(--plum-800); border-radius: var(--radius-sm); overflow: hidden; }
    .seg button { border: 0; background: #fff; color: var(--plum-800); padding: 0.3rem 0.7rem; font-weight: 600; font-size: 0.82rem; cursor: pointer; }
    .seg button.active { background: var(--plum-800); color: #fff; }
    .gb-layout { display: grid; grid-template-columns: 1fr 290px; gap: 0.85rem; align-items: start; }
    .grid-scroll { max-height: 66vh; }
    .click-row { cursor: pointer; }
    .click-row.selected { background: var(--plum-100); }
    .avg-row { background: var(--plum-50); font-weight: 700; }
    .pos { color: var(--green-700); }
    .neg { color: var(--red-700); }
    .link-btn { background: transparent; border: 0; color: var(--plum-600); font-weight: 700; cursor: pointer; text-decoration: underline; }
    .sec-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 0.6rem; gap: 0.5rem; }
    .head-btns { display: flex; gap: 0.4rem; }
    .mark-input { width: 60px; text-align: right; padding: 0.2rem 0.35rem; border: 1px solid var(--border); border-radius: 4px; font-variant-numeric: tabular-nums; }
    .preview-card { display: flex; flex-direction: column; gap: 0.65rem; }
    .pv-head h2 { margin: 0.1rem 0 0; }
    .eyebrow { font-size: 0.66rem; font-weight: 800; letter-spacing: 0.06em; color: var(--copper-600); }
    .pv-list { display: flex; flex-direction: column; gap: 0.28rem; }
    .pv-row { display: grid; grid-template-columns: 1fr auto auto; gap: 0.4rem; font-size: 0.82rem; align-items: center; }
    .pv-kpis { display: grid; grid-template-columns: 1fr 1fr; gap: 0.4rem; }
    .pv-kpis > div { background: var(--plum-50); border: 1px solid var(--border); border-radius: 6px; padding: 0.35rem 0.5rem; display: flex; flex-direction: column; }
    .pv-kpis span { font-size: 0.65rem; color: var(--ink-500); font-weight: 700; }
    .edit-panel { display: flex; flex-direction: column; gap: 0.5rem; }
    .edit-list { display: flex; flex-direction: column; gap: 0.35rem; }
    .edit-row { display: grid; grid-template-columns: 1fr 48px 52px 24px; gap: 0.25rem; }
    .edit-row input { min-height: 28px; padding: 0.15rem 0.3rem; border: 1px solid var(--border); border-radius: 4px; font-size: 0.78rem; }
    .icon-btn { border: 0; background: transparent; color: var(--red-700); font-weight: 800; cursor: pointer; }
    .hint { margin: 0; font-size: 0.78rem; color: var(--ink-500); }
    .mt { margin-top: 0.45rem; }
  `,
})
export class GradebookComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly router = inject(Router);
  readonly Math = Math;

  readonly classes = signal<ClassListItem[]>([]);
  readonly lists = signal<AdminLists | null>(null);
  readonly viewMode = signal<'marks' | 'assess'>('marks');
  readonly termMarks = signal<GradebookTermMarksView | null>(null);
  readonly assessView = signal<GradebookAssessmentsView | null>(null);
  readonly previewLearnerId = signal<number | null>(null);
  readonly previewRc = signal<ReportCardView | null>(null);
  readonly scoreGrid = signal<(number | null)[][]>([]);
  readonly editItems = signal<AssessmentEditItem[]>([]);
  readonly dirtyMarks = signal(false);
  readonly savingMarks = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);

  classId = 0;
  termId = 0;
  subjectId = 0;
  applyToGrade = false;

  readonly canSetupTerm = computed(() => {
    const r = this.state.user()?.role;
    return r === 'admin' || r === 'office';
  });

  readonly editWeightTotal = computed(() =>
    this.editItems().reduce((s, i) => s + (Number(i.weight) || 0), 0)
  );

  async ngOnInit(): Promise<void> {
    try {
      const [classes, lists, settings] = await Promise.all([
        this.api.classesList(),
        this.api.adminListsGet(),
        this.api.settingsGetAll(),
      ]);
      this.classes.set(classes);
      this.lists.set(lists);
      this.classId = classes[0]?.id || 0;
      this.termId = Number(settings['current_term_id']) || lists.terms[lists.terms.length - 1]?.id || 0;
      this.subjectId = lists.subjects[0]?.id || 0;
      await this.reload();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async setMode(m: 'marks' | 'assess'): Promise<void> {
    this.viewMode.set(m);
    await this.reload();
  }

  async reload(): Promise<void> {
    if (!this.classId || !this.termId) return;
    this.error.set(null);
    this.notice.set(null);
    try {
      if (this.viewMode() === 'marks') {
        const tm = await this.api.gradebookTermMarks(this.classId, this.termId);
        this.termMarks.set(tm);
        if (tm.rows.length) {
          await this.loadPreview(tm.rows[0].learner_id);
        } else {
          this.previewRc.set(null);
        }
      } else if (this.subjectId) {
        const av = await this.api.gradebookAssessmentsLoad(this.classId, this.termId, this.subjectId);
        this.assessView.set(av);
        this.scoreGrid.set(av.rows.map((r) => [...r.scores]));
        this.editItems.set(
          av.assessments.map((a) => ({
            id: a.id,
            original_name: a.name,
            name: a.name,
            weight: a.weight,
            out_of: a.out_of,
            assessment_date: a.assessment_date,
          }))
        );
        this.applyToGrade = false;
        this.dirtyMarks.set(false);
      }
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadPreview(learnerId: number): Promise<void> {
    this.previewLearnerId.set(learnerId);
    try {
      this.previewRc.set(await this.api.reportCardGet(learnerId, this.termId));
    } catch {
      this.previewRc.set(null);
    }
  }

  setScore(ri: number, ci: number, val: unknown): void {
    const parsed = val === '' || val === null || val === undefined ? null : Number(val);
    this.scoreGrid.update((g) => g.map((row, rIdx) => (rIdx === ri ? row.map((v, cIdx) => (cIdx === ci ? parsed : v)) : row)));
    this.dirtyMarks.set(true);
  }

  onGridKey(ev: KeyboardEvent, ri: number, ci: number, maxR: number, maxC: number): void {
    let nr = ri;
    let nc = ci;
    if (ev.key === 'ArrowDown' || ev.key === 'Enter') { nr = Math.min(maxR - 1, ri + 1); ev.preventDefault(); }
    else if (ev.key === 'ArrowUp') { nr = Math.max(0, ri - 1); ev.preventDefault(); }
    else if (ev.key === 'ArrowRight') { nc = Math.min(maxC - 1, ci + 1); }
    else if (ev.key === 'ArrowLeft') { nc = Math.max(0, ci - 1); }
    else return;
    const el = document.querySelector<HTMLInputElement>(`input[data-r="${nr}"][data-c="${nc}"]`);
    el?.focus();
    el?.select();
  }

  onGridPaste(ev: ClipboardEvent, ri: number, ci: number, maxR: number, maxC: number): void {
    const text = ev.clipboardData?.getData('text/plain');
    if (!text || (!text.includes('\t') && !text.includes('\n'))) return;
    ev.preventDefault();
    const lines = text.replace(/\r/g, '').split('\n').filter((l) => l.length > 0);
    this.scoreGrid.update((grid) => {
      const next = grid.map((r) => [...r]);
      lines.forEach((line, dr) => {
        const rr = ri + dr;
        if (rr >= maxR) return;
        line.split('\t').forEach((cell, dc) => {
          const cc = ci + dc;
          if (cc >= maxC) return;
          const t = cell.trim();
          next[rr][cc] = t === '' ? null : (Number.isFinite(Number(t)) ? Number(t) : next[rr][cc]);
        });
      });
      return next;
    });
    this.dirtyMarks.set(true);
  }

  async saveMarks(): Promise<void> {
    const av = this.assessView();
    if (!av) return;
    this.savingMarks.set(true);
    this.error.set(null);
    try {
      const entries = [];
      for (let ri = 0; ri < av.rows.length; ri++) {
        for (let ci = 0; ci < av.assessments.length; ci++) {
          entries.push({
            assessment_id: av.assessments[ci].id,
            learner_id: av.rows[ri].learner_id,
            score: this.scoreGrid()[ri]?.[ci] ?? null,
          });
        }
      }
      const updated = await this.api.gradebookMarksSave({
        class_id: this.classId,
        term_id: this.termId,
        subject_id: this.subjectId,
        entries,
      });
      this.assessView.set(updated);
      this.scoreGrid.set(updated.rows.map((r) => [...r.scores]));
      this.dirtyMarks.set(false);
      await this.state.refreshShell();
      this.notice.set('Marks saved.');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.savingMarks.set(false);
    }
  }

  addEditItem(): void {
    this.editItems.update((l) => [...l, { name: '', weight: 0, out_of: 100, assessment_date: null }]);
  }

  removeEditItem(idx: number): void {
    this.editItems.update((l) => l.filter((_, i) => i !== idx));
  }

  async saveAssessments(): Promise<void> {
    this.error.set(null);
    try {
      const res = await this.api.gradebookAssessmentsSave({
        class_id: this.classId,
        term_id: this.termId,
        subject_id: this.subjectId,
        apply_to_grade: this.applyToGrade,
        items: this.editItems().filter((i) => i.name.trim().length > 0),
      });
      await this.reload();
      this.notice.set(
        `Saved across ${res.classes_updated} class(es)` +
          (res.archived_count ? ` (${res.archived_count} archived with history kept)` : '') +
          (res.weight_warning ? ` · Warning: weights sum to ${res.weight_total}%` : '')
      );
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async setupTerm(): Promise<void> {
    this.error.set(null);
    try {
      const n = await this.api.gradebookSetupTerm(this.termId);
      await this.reload();
      this.notice.set(`Created ${n} default assessment(s).`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  openReport(learnerId: number): void {
    void this.router.navigate(['/reports'], {
      queryParams: { classId: this.classId, termId: this.termId, learnerId },
    });
  }

  async exportActive(format: 'csv' | 'xlsx'): Promise<void> {
    this.error.set(null);
    if (this.viewMode() === 'marks') {
      const dest = await this.api.saveExportFile('skulli-gradebook-term-marks', format);
      if (!dest) return;
      try {
        const count = await this.api.exportGradebookTermMarks(this.classId, this.termId, format, dest);
        this.notice.set(`Exported ${count} rows to ${dest}.`);
      } catch (err) {
        this.error.set(extractError(err));
      }
    } else {
      const dest = await this.api.saveExportFile('skulli-gradebook-assessments', format);
      if (!dest) return;
      try {
        const count = await this.api.exportGradebookAssessments(
          this.classId,
          this.termId,
          this.subjectId,
          format,
          dest
        );
        this.notice.set(`Exported ${count} rows to ${dest}.`);
      } catch (err) {
        this.error.set(extractError(err));
      }
    }
  }
}
