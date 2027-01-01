import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {AssessmentDto, ClassDto, GradebookResult, MarkEntry, TermDto} from '../../core/models';

@Component({
  selector: 'app-gradebook',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Gradebook</h1>
      </div>

      <div class="card controls">
        <div class="field" style="width:200px; display:inline-block; margin-right:12px;">
          <label>Term</label>
          <select [(ngModel)]="termId" (change)="onTermChange()">
            <option value="">-- term --</option>
            <option *ngFor="let t of terms" [value]="t.id">{{ t.year_name }} · {{ t.name }}</option>
          </select>
        </div>
        <div class="field" style="width:200px; display:inline-block; margin-right:12px;">
          <label>Class</label>
          <select [(ngModel)]="classId" (change)="loadGrid()">
            <option value="">-- class --</option>
            <option *ngFor="let c of classes" [value]="c.id">{{ c.label }} ({{ c.grade_name }}{{ c.stream ? c.stream : '' }})</option>
          </select>
        </div>
        <div class="field" style="display:inline-block; margin-right:12px; align-self:end;">
          <button class="btn" (click)="setupDefaults()">Set up default assessments</button>
        </div>
        <div class="meta" *ngIf="weightsWarn">{{ weightsWarn }}</div>
        <div class="error" *ngIf="err">{{ err }}</div>
      </div>

      <div *ngIf="grid" class="card grid-card">
        <h3>{{ grid.term }} · {{ grid.class_label }}</h3>

        <div class="paste-box">
          <textarea #pasteInput (paste)="onPaste($event)" placeholder="Paste from Excel here (learner no, then one mark per assessment column)"></textarea>
        </div>

        <div class="table-wrap">
          <table class="table grid-table">
            <thead>
              <tr>
                <th>Learner</th><th>No.</th>
                <th *ngFor="let a of assessments" class="mark-header">{{ a.name }}<br/><small>{{ a.subject_name }} · w{{ a.weight }}/{{ a.out_of }}</small></th>
                <th>Avg</th><th>Change</th><th>Pos</th><th>Band</th>
              </tr>
            </thead>
            <tbody>
              <tr *ngFor="let l of grid.learners; trackBy: trackLearner">
                <td class="name-cell">{{ l.first_name }} {{ l.last_name }}</td>
                <td>{{ l.learner_no }}</td>
                <td *ngFor="let a of assessments" class="mark-cell">
                  <input type="number" [value]="markFor(l.learner_id, a.id)" (change)="saveMark(l.learner_id, a.id, $event)" min="0" [max]="a.out_of" step="1" />
                </td>
                <td class="avg">{{ l.term_average != null ? l.term_average : '—' }}</td>
                <td class="chg" [class.down]="l.change != null && l.change < 0">{{ l.change != null ? (l.change > 0 ? '+' : '') + l.change.toFixed(1) : '—' }}</td>
                <td>{{ l.position || '—' }}</td>
                <td class="band">{{ l.band }}</td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="legend">Enter marks per assessment (0–out_of). Saved on change. Band from Admin > Grade Bands.</div>
      </div>

      <div *ngIf="!grid && termId && classId" class="empty">No data. Set up assessments first.</div>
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
    select, input { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .btn { padding: 8px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn:hover { filter: brightness(0.95); }
    .meta { margin-left: auto; color: #b00020; font-weight: 700; font-size: 0.85rem; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
    h3 { margin: 0 0 10px 0; color: #6b2a4a; font-size: 1.1rem; }
    .paste-box { margin-bottom: 8px; }
    .paste-box textarea { width: 100%; height: 60px; font-family: monospace; font-size: 0.8rem; }
    .table-wrap { overflow-x: auto; }
    .grid-table { width: 100%; border-collapse: collapse; font-size: 0.8rem; margin-top: 8px; }
    .grid-table th { text-align: left; color: #6b5b63; padding: 5px 6px; border-bottom: 2px solid #6b2a4a; background: #faf6f7; }
    .grid-table th small { font-weight: 400; color: #999; display: block; font-size: 0.7rem; }
    .grid-table td { padding: 5px 6px; border-bottom: 1px solid #f0ebeC; }
    .grid-table tr:hover { background: #fdf3f4; }
    .name-cell { font-weight: 700; }
    .mark-cell { width: 44px; }
    .mark-cell input { width: 34px; text-align: center; }
    .mark-header { white-space: normal; }
    .avg, .chg, .pos, .band { text-align: center; font-weight: 700; }
    .chg.down { color: #b00020; }
    .band { text-transform: uppercase; font-size: 0.75rem; }
    .legend { font-size: 0.8rem; color: #6b5b63; margin-top: 6px; }
    .empty { color: #6b5b63; margin-top: 16px; }
  `],
})
export class GradebookComponent implements OnInit {
  terms: TermDto[] = [];
  classes: ClassDto[] = [];
  termId: number | null = null;
  classId: number | null = null;
  grid: GradebookResult | null = null;
  assessments: AssessmentDto[] = [];
  learnerMarks: Map<number, Map<number, number>> = new Map(); // learner_id -> assessment_id -> mark
  err = '';
  weightsWarn = '';

  constructor(private api: ApiService) {}

  async ngOnInit() {
    this.terms = await this.api.listTerms();
    this.classes = await this.api.listClasses();
  }

  async onTermChange() {
    this.grid = null;
    this.assessments = [];
    this.learnerMarks = new Map();
    if (this.termId) {
      this.assessments = await this.api.listAssessments(this.termId, undefined);
    }
  }

  async loadGrid() {
    this.grid = null;
    this.err = '';
    this.learnerMarks = new Map();
    if (!this.termId || !this.classId) return;
    try {
      this.grid = await this.api.gradebookGrid(this.termId, this.classId);
      this.weightsWarn = this.grid.weights_warn ?? '';
      this.assessments = await this.api.listAssessments(this.termId, this.classId);
      // load marks per assessment
      for (const a of this.assessments) {
        const marks = await this.api.listMarks(a.id);
        if (!this.learnerMarks.has(a.id)) this.learnerMarks.set(a.id, new Map());
        const mMap = this.learnerMarks.get(a.id)!;
        for (const m of marks) mMap.set(m.learner_id, parseInt(m.mark, 10));
      }
    } catch (e: any) {
      this.err = e?.message ?? 'Failed to load gradebook';
    }
  }

  markFor(learnerId: number, assessmentId: number): number | null {
    return this.learnerMarks.get(assessmentId)?.get(learnerId) ?? null;
  }

  async saveMark(learnerId: number, assessmentId: number, event: Event) {
    const v = (event.target as HTMLInputElement).value;
    const mark = parseInt(v, 10);
    if (isNaN(mark)) return;
    const assessment = this.assessments.find(a => a.id === assessmentId);
    if (!assessment) return;
    if (mark < 0 || mark > assessment.out_of) { alert('Mark out of range'); return; }
    this.learnerMarks.get(assessmentId)!.set(learnerId, mark);
    try {
      await this.api.upsertMark({ assessment_id: assessmentId, marks: [{ learner_id: learnerId, mark }] });
    } catch (e: any) {
      this.err = e?.message ?? 'Failed to save mark';
    }
  }

  async setupDefaults() {
    if (!this.termId || !this.classId) { alert('Select term and class first'); return; }
    const defaults = [
      { name: 'Test 1', weight: 20, out_of: 100 },
      { name: 'Assignment', weight: 15, out_of: 100 },
      { name: 'Project', weight: 15, out_of: 100 },
      { name: 'Term exam', weight: 50, out_of: 100 },
    ];
    for (const d of defaults) {
      await this.api.upsertAssessment({ term_id: this.termId, class_id: this.classId, subject_id: 1, name: d.name, weight: d.weight, out_of: d.out_of, date: null });
    }
    alert('Default assessments created. Assign subjects via edit.');
    this.loadGrid();
  }

  trackLearner = (_: number, l: any) => l.learner_id;

  async onPaste(e: ClipboardEvent) {
    e.preventDefault();
    const text = e.clipboardData?.getData('text') || '';
    const lines = text.split('\n').filter(l => l.trim());
    if (!this.termId || !this.classId) return;
    const learnerMap = new Map<string, number>();
    for (const l of (this.grid?.learners ?? [])) learnerMap.set(l.learner_no, l.learner_id);
    const byAssessment = new Map<number, MarkEntry[]>();
    for (const line of lines) {
      const cells = line.split(/\t|,/).map(c => c.trim());
      if (cells.length < 2) continue;
      const lid = learnerMap.get(cells[0]);
      if (!lid) continue;
      for (let i = 1; i < cells.length; i++) {
        const m = parseInt(cells[i], 10);
        if (isNaN(m)) continue;
        const a = this.assessments[i - 1];
        if (!a) continue;
        if (!byAssessment.has(a.id)) byAssessment.set(a.id, []);
        byAssessment.get(a.id)!.push({ learner_id: lid, mark: m });
      }
    }
    for (const [aid, marks] of byAssessment) {
      await this.api.upsertMark({ assessment_id: aid, marks });
    }
    this.loadGrid();
  }
}
