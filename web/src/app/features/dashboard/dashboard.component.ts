import {Component, OnInit} from '@angular/core';
import {NgFor, NgIf} from '@angular/common';
import {FormsModule} from '@angular/forms';
import {MoneyPipe} from '../../shared/pipes/money.pipe';
import {ApiService} from '../../core/services/api.service';
import {DashboardDto, DashboardKpiDto, GradebookLearnerDto, MoverDto, TermDto} from '../../core/models';

@Component({
  selector: 'app-dashboard',
  standalone: true,
  imports: [NgFor, NgIf, FormsModule, MoneyPipe],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Dashboard</h1>
        <div class="field" style="display:inline-block; margin-left:auto; align-self:center;">
          <label>Term</label>
          <select [(ngModel)]="termId" (change)="load()">
            <option value="">Current term</option>
            <option *ngFor="let t of terms" [value]="t.id">{{ t.year_name }} · {{ t.name }}</option>
          </select>
        </div>
      </div>

      <div class="kpis">
        <div class="kpi"><div class="v">{{ kpi?.learners }}</div><div class="l">Learners</div></div>
        <div class="kpi"><div class="v">{{ kpi?.classes }}</div><div class="l">Classes</div></div>
        <div class="kpi"><div class="v">{{ kpi?.teachers }}</div><div class="l">Teachers</div></div>
        <div class="kpi"><div class="v">{{ kpi?.registers_taken_today }} / {{ kpi?.registers_expected_today }}</div><div class="l">Registers today</div></div>
        <div class="kpi"><div class="v">{{ kpi?.present_today }} / {{ kpi?.enrolled_today }}</div><div class="l">Present today</div></div>
        <div class="kpi"><div class="v">{{ kpi?.billed_minor | money }}</div><div class="l">Billed</div></div>
        <div class="kpi"><div class="v">{{ kpi?.paid_minor | money }}</div><div class="l">Paid</div></div>
        <div class="kpi"><div class="v" [class.bad]="kpi?.overdue_learners! > 0">{{ kpi?.overdue_learners }}</div><div class="l">Overdue learners</div></div>
        <div class="kpi"><div class="v" [class.bad]="kpi?.at_risk! > 0">{{ kpi?.at_risk }}</div><div class="l">At risk</div></div>
        <div class="kpi"><div class="v">{{ kpi?.watch_list }}</div><div class="l">Watch list</div></div>
      </div>

      <div class="row2" *ngIf="dashboard">
        <div class="card half">
          <h2>Register heat map</h2>
          <div class="heatmap">
            <div class="hm-header"><div class="hm-cell"></div>
              <div class="hm-cell date" *ngFor="let d of heatmapDates">{{ d }}</div>
            </div>
            <div class="hm-body" *ngFor="let c of heatmapClasses">
              <div class="hm-cell label">{{ c }}</div>
              <div class="hm-cell" *ngFor="let d of heatmapDates" [class.taken]="cellTaken(c, d)" [class.not-taken]="!cellTaken(c, d)">
                {{ cellPresent(c, d) }} / {{ cellEnrolled(c, d) }}
              </div>
            </div>
          </div>
        </div>

        <div class="card half">
          <h2>Weekly attendance</h2>
          <div class="weekly">
            <div class="wk-bar" *ngFor="let w of dashboard.weekly" [style.width.%]="w.pct">
              {{ w.week }} {{ (w.pct).toFixed(0) }}%
            </div>
          </div>
        </div>

        <div class="card half">
          <h2>Grade spread</h2>
          <div class="spread">
            <div class="sp-bar" *ngFor="let g of dashboard.grade_spread" [style.width.%]="g.count * 10">
              {{ g.band }}: {{ g.count }}
            </div>
          </div>
        </div>

        <div class="card half">
          <h2>Biggest movers</h2>
          <table class="table">
            <thead><tr><th>Learner</th><th>Class</th><th>Prev</th><th>Curr</th><th>Change</th></tr></thead>
            <tbody>
              <tr *ngFor="let m of dashboard.biggest_movers; trackBy: trackMover">
                <td>{{ m.first_name }} {{ m.last_name }}</td><td>{{ m.class_label }}</td>
                <td>{{ m.prev_avg != null ? m.prev_avg : '—' }}</td>
                <td>{{ m.curr_avg != null ? m.curr_avg : '—' }}</td>
                <td [class.down]="m.change! < 0">{{ m.change != null ? (m.change > 0 ? '+' : '') + m.change.toFixed(1) : '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <div class="card" *ngIf="dashboard">
        <h2>Class leaderboard (top 10)</h2>
        <table class="table">
          <thead><tr><th>Pos</th><th>Learner</th><th>Avg</th><th>Change</th><th>Band</th></tr></thead>
          <tbody>
            <tr *ngFor="let l of dashboard.leaderboard; trackBy: trackLearner">
              <td>{{ l.position }}</td><td>{{ l.first_name }} {{ l.last_name }}</td>
              <td>{{ l.term_average != null ? l.term_average : '—' }}</td>
              <td [class.down]="l.change! < 0">{{ l.change != null ? (l.change > 0 ? '+' : '') + l.change.toFixed(1) : '—' }}</td>
              <td>{{ l.band }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="error" *ngIf="err">{{ err }}</div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    select { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .kpis { display: flex; gap: 10px; flex-wrap: wrap; margin-bottom: 14px; }
    .kpi { background: #fff; border: 1px solid #e8dede; border-radius: 8px; padding: 10px 12px; min-width: 110px; text-align: center; }
    .kpi .v { font-size: 1.5rem; font-weight: 800; color: #6b2a4a; }
    .kpi .v.bad { color: #b00020; }
    .kpi .l { font-size: 0.75rem; color: #6b5b63; }
    .row2 { display: flex; gap: 14px; flex-wrap: wrap; margin-bottom: 14px; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .card.half { flex: 1; min-width: 260px; }
    h2 { font-size: 1.1rem; margin: 0 0 10px 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 4px; }
    .heatmap { font-size: 0.75rem; }
    .hm-header { display: flex; border-bottom: 2px solid #6b2a4a; margin-bottom: 4px; }
    .hm-body { display: flex; border-bottom: 1px solid #f0ebeC; margin-bottom: 2px; }
    .hm-cell { padding: 3px 6px; min-width: 44px; text-align: center; }
    .hm-cell.label { text-align: left; font-weight: 700; color: #6b2a4a; }
    .hm-cell.date { font-weight: 700; color: #6b5b63; }
    .hm-cell.taken { background: #e3f2e3; }
    .hm-cell.not-taken { background: #fdecec; }
    .weekly { display: flex; flex-direction: column; gap: 4px; }
    .wk-bar { background: #e07a5f; color: #fff; padding: 4px 8px; border-radius: 4px; font-size: 0.85rem; }
    .spread { display: flex; flex-direction: column; gap: 4px; }
    .sp-bar { background: #6b2a4a; color: #fff; padding: 4px 8px; border-radius: 4px; font-size: 0.85rem; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 2px solid #6b2a4a; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .chg.down, .down { color: #b00020; }
    .empty { color: #6b5b63; margin-top: 10px; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
  `],
})
export class DashboardComponent implements OnInit {
  terms: TermDto[] = [];
  termId: number | null = null;
  dashboard: DashboardDto | null = null;
  kpi: DashboardKpiDto | null = null;
  err = '';

  heatmapDates: string[] = [];
  heatmapClasses: string[] = [];

  constructor(private api: ApiService) {}

  async ngOnInit() {
    this.terms = await this.api.listTerms();
    await this.load();
  }

  async load() {
    this.err = '';
    try {
      this.dashboard = await this.api.dashboardOverview(this.termId ?? undefined);
      this.kpi = this.dashboard.kpi;
      this.buildHeatmapAxes();
    } catch (e: any) {
      this.err = e?.message ?? 'Failed to load dashboard';
    }
  }

  buildHeatmapAxes() {
    this.heatmapClasses = [];
    this.heatmapDates = [];
    if (!this.dashboard) return;
    const classes = [...new Set(this.dashboard.heatmap.map(h => h.class_label))];
    const dates = [...new Set(this.dashboard.heatmap.map(h => h.date))].sort();
    this.heatmapClasses = classes;
    this.heatmapDates = dates;
  }

  cellTaken(c: string, d: string): boolean {
    return !!this.dashboard?.heatmap.find(h => h.class_label === c && h.date === d && h.taken);
  }
  cellPresent(c: string, d: string): number {
    return this.dashboard?.heatmap.find(h => h.class_label === c && h.date === d)?.present ?? 0;
  }
  cellEnrolled(c: string, d: string): number {
    return this.dashboard?.heatmap.find(h => h.class_label === c && h.date === d)?.enrolled ?? 0;
  }

  trackMover = (_: number, m: MoverDto) => m.learner_id;
  trackLearner = (_: number, l: GradebookLearnerDto) => l.learner_id;
}
