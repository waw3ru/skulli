import { Component, OnInit, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import type { EChartsOption } from 'echarts';
import { AppStateService } from '../../core/app-state.service';
import { TauriApiService, extractError } from '../../core/tauri-api.service';
import {
  AdminDashboardView,
  GradeBandCount,
  HeatmapCell,
  TeacherDashboardView,
} from '../../core/models';
import { EChartComponent } from '../../shared/echart.component';

const PLUM = '#3E2353';
const PLUM_MID = '#6B428A';
const COPPER = '#C8682C';
const COPPER_SOFT = '#F0A774';
const GREEN = '#1F7A3D';
const RED = '#B42318';
const PALETTE = ['#3E2353', '#C8682C', '#6B428A', '#F0A774', '#1F7A3D', '#8C62AA', '#D97B3E'];

@Component({
  selector: 'app-dashboard',
  standalone: true,
  imports: [FormsModule, EChartComponent],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>{{ activeView() === 'teacher' ? 'Teacher Dashboard' : 'School Analytics Dashboard' }}</h1>
          <p class="subtitle">
            @if (activeView() === 'teacher' && teacherData(); as td) {
              {{ td.teacher_name }} · {{ td.term_name }}
              @if (td.homeroom_classes.length) { · Homeroom: {{ td.homeroom_classes.join(', ') }} }
              @if (td.taught_subjects.length) { · Subjects: {{ td.taught_subjects.join(', ') }} }
            } @else if (adminData(); as ad) {
              Whole-school analytics · {{ ad.term_name }} · as of {{ ad.as_of_date }}
            }
          </p>
        </div>

        <div class="controls">
          @if (!isTeacherRole()) {
            <div class="seg-toggle" role="tablist" aria-label="Dashboard view">
              <button
                type="button"
                role="tab"
                [attr.aria-selected]="activeView() === 'admin'"
                [class.active]="activeView() === 'admin'"
                (click)="switchView('admin')"
              >Admin</button>
              <button
                type="button"
                role="tab"
                [attr.aria-selected]="activeView() === 'teacher'"
                [class.active]="activeView() === 'teacher'"
                (click)="switchView('teacher')"
              >Teacher</button>
            </div>
          }

          @if (activeView() === 'teacher' && !isTeacherRole() && teacherOptions().length) {
            <select
              aria-label="Inspect teacher"
              [ngModel]="selectedTeacherId()"
              (ngModelChange)="onTeacherChange($event)"
            >
              @for (t of teacherOptions(); track t.id) {
                <option [ngValue]="t.id">{{ t.name }} {{ t.homeroom_count ? '(' + t.homeroom_count + ' class)' : '' }}</option>
              }
            </select>
          }

          <select
            aria-label="Select term"
            [ngModel]="selectedTermId()"
            (ngModelChange)="onTermChange($event)"
          >
            @for (t of termOptions(); track t.id) {
              <option [ngValue]="t.id">{{ t.name }}</option>
            }
          </select>
          <button type="button" class="btn btn-secondary btn-sm" (click)="refresh()">Refresh</button>
        </div>
      </div>

      @if (error()) {
        <div class="banner banner-error" role="alert">{{ error() }}</div>
      }

      @if (loading()) {
        <div class="card">Loading analytics…</div>
      } @else if (activeView() === 'admin' && adminData(); as ad) {
        <!-- Admin KPI Strip -->
        <div class="kpi-row">
          <div class="kpi-card">
            <span class="kpi-label">Active Learners</span>
            <span class="kpi-val">{{ ad.active_learners }}</span>
            <span class="kpi-sub">{{ ad.total_classes }} classes</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">Attendance</span>
            <span class="kpi-val">{{ pct(ad.school_attendance_pct) }}</span>
            <span class="kpi-sub">Today: {{ ad.registers_taken_today }}/{{ ad.registers_taken_today + ad.registers_not_taken_today }} reg.</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">School Average</span>
            <span class="kpi-val">{{ num(ad.school_term_average) }}%</span>
            <span class="kpi-sub">{{ ad.prev_term_name ? 'vs ' + ad.prev_term_name : ad.term_name }}</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">At Risk / Watch</span>
            <span class="kpi-val kpi-red">{{ ad.at_risk_count }}</span>
            <span class="kpi-sub">{{ ad.watch_list_count }} on watch list</span>
          </div>
          @if (ad.use_fees) {
            <div class="kpi-card">
              <span class="kpi-label">Fees Collected</span>
              <span class="kpi-val kpi-green">{{ money(ad.paid_minor, ad.currency_symbol, ad.currency_decimals) }}</span>
              <span class="kpi-sub">Bal {{ money(ad.balance_minor, ad.currency_symbol, ad.currency_decimals) }} · {{ ad.overdue_learners }} overdue</span>
            </div>
          }
        </div>

        <!-- Heatmap & Weekly Trend -->
        <div class="grid-wide">
          <section class="card">
            <h2>Register Heatmap (Last 20 Weekdays)</h2>
            <app-echart [options]="adminHeatmapOpt()" height="340px" />
          </section>
          <section class="card">
            <h2>Weekly Attendance Trend</h2>
            <app-echart [options]="adminWeeklyOpt()" height="340px" />
          </section>
        </div>

        <!-- Leaderboard & Grade Spread -->
        <div class="grid-2">
          <section class="card">
            <h2>Class Performance Leaderboard (Term Avg %)</h2>
            <app-echart [options]="adminLeaderboardOpt()" height="310px" />
          </section>
          <section class="card">
            <h2>Grade Band Distribution</h2>
            <app-echart [options]="gradeSpreadOpt(ad.grade_spread)" height="310px" />
          </section>
        </div>

        <!-- Fees Chart & Biggest Movers -->
        <div class="grid-2">
          @if (ad.use_fees) {
            <section class="card">
              <h2>Fees Collected vs Outstanding by Class</h2>
              <app-echart [options]="adminFeesOpt()" height="300px" />
            </section>
          }
          <section class="card">
            <h2>Biggest Movers {{ ad.prev_term_name ? '(vs ' + ad.prev_term_name + ')' : '' }}</h2>
            <div class="movers-grid">
              <div>
                <h3 class="mover-head up">Top Improvers</h3>
                @for (m of ad.top_improvers; track m.learner_id) {
                  <div class="mover-row">
                    <span><strong>{{ m.full_name }}</strong> <span class="muted">({{ m.class_code }})</span></span>
                    <span class="badge badge-green">+{{ m.change.toFixed(1) }}</span>
                  </div>
                } @empty {
                  <p class="empty">No improvers yet.</p>
                }
              </div>
              <div>
                <h3 class="mover-head down">Biggest Drops</h3>
                @for (m of ad.top_decliners; track m.learner_id) {
                  <div class="mover-row">
                    <span><strong>{{ m.full_name }}</strong> <span class="muted">({{ m.class_code }})</span></span>
                    <span class="badge badge-red">{{ m.change.toFixed(1) }}</span>
                  </div>
                } @empty {
                  <p class="empty">No decliners yet.</p>
                }
              </div>
            </div>
          </section>
        </div>
      } @else if (activeView() === 'teacher' && teacherData(); as td) {
        <!-- Teacher Performance KPI Strip -->
        <div class="kpi-row">
          <div class="kpi-card">
            <span class="kpi-label">Register Compliance</span>
            <span class="kpi-val">{{ pct(td.register_compliance_pct) }}</span>
            <span class="kpi-sub">{{ td.registers_taken_count }} / {{ td.registers_expected_count }} days taken</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">Marking Completion</span>
            <span class="kpi-val">{{ pct(td.marking_completion_pct) }}</span>
            <span class="kpi-sub">{{ td.marks_entered_count }} / {{ td.marks_expected_count }} marks entered</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">My Classes Avg</span>
            <span class="kpi-val kpi-copper">{{ num(td.my_term_average) }}%</span>
            <span class="kpi-sub">School avg: {{ num(td.school_term_average) }}%</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">My Attendance</span>
            <span class="kpi-val">{{ pct(td.my_attendance_pct) }}</span>
            <span class="kpi-sub">School: {{ pct(td.school_attendance_pct) }}</span>
          </div>
          <div class="kpi-card">
            <span class="kpi-label">Learners Needing Support</span>
            <span class="kpi-val kpi-red">{{ td.my_at_risk_count }}</span>
            <span class="kpi-sub">{{ td.my_watch_list_count }} watch · {{ td.my_learner_count }} total</span>
          </div>
        </div>

        <!-- Subject Performance vs School & Weekly Attendance -->
        <div class="grid-2">
          <section class="card">
            <h2>Subject Performance: My Classes vs School Avg</h2>
            <app-echart [options]="teacherSubjectOpt()" height="300px" />
          </section>
          <section class="card">
            <h2>Weekly Attendance by Class</h2>
            <app-echart [options]="teacherWeeklyOpt()" height="300px" />
          </section>
        </div>

        <!-- Heatmap & Grade Spread -->
        <div class="grid-2">
          <section class="card">
            <h2>My Classes Register Heatmap</h2>
            <app-echart [options]="teacherHeatmapOpt()" height="260px" />
          </section>
          <section class="card">
            <h2>Grade Spread (My Learners)</h2>
            <app-echart [options]="gradeSpreadOpt(td.grade_spread)" height="260px" />
          </section>
        </div>

        <!-- Attention List & Movers -->
        <div class="grid-2">
          <section class="card">
            <h2>Learners Needing Attention</h2>
            @if (td.attention_learners.length === 0) {
              <p class="empty">All learners in your classes are on track.</p>
            } @else {
              <div class="table-wrap" tabindex="0" role="region" aria-label="Learners needing attention">
                <table class="data-table">
                  <thead>
                    <tr><th>Learner</th><th>Class</th><th class="num">Attend.</th><th class="num">Avg</th><th class="num">Chg</th><th>Status</th></tr>
                  </thead>
                  <tbody>
                    @for (l of td.attention_learners; track l.learner_id) {
                      <tr>
                        <th>{{ l.full_name }}</th>
                        <td>{{ l.class_code }}</td>
                        <td class="num">{{ pct(l.attendance_pct) }}</td>
                        <td class="num">{{ num(l.term_average) }}</td>
                        <td class="num">{{ l.avg_change != null ? (l.avg_change > 0 ? '+' : '') + l.avg_change.toFixed(1) : '—' }}</td>
                        <td>
                          <span class="badge" [class.badge-red]="l.is_at_risk" [class.badge-amber]="!l.is_at_risk">
                            {{ l.is_at_risk ? 'At risk (' + l.flags + ')' : 'Watch' }}
                          </span>
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            }
          </section>

          <section class="card">
            <h2>Biggest Movers in My Classes</h2>
            <div class="movers-grid">
              <div>
                <h3 class="mover-head up">Improvers</h3>
                @for (m of td.top_improvers; track m.learner_id) {
                  <div class="mover-row">
                    <span><strong>{{ m.full_name }}</strong> <span class="muted">({{ m.class_code }})</span></span>
                    <span class="badge badge-green">+{{ m.change.toFixed(1) }}</span>
                  </div>
                } @empty {
                  <p class="empty">No improvers yet.</p>
                }
              </div>
              <div>
                <h3 class="mover-head down">Decliners</h3>
                @for (m of td.top_decliners; track m.learner_id) {
                  <div class="mover-row">
                    <span><strong>{{ m.full_name }}</strong> <span class="muted">({{ m.class_code }})</span></span>
                    <span class="badge badge-red">{{ m.change.toFixed(1) }}</span>
                  </div>
                } @empty {
                  <p class="empty">No decliners yet.</p>
                }
              </div>
            </div>
          </section>
        </div>
      }
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 1rem; }
    .page-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.4rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.6rem; font-size: 0.98rem; color: var(--plum-900); }
    .subtitle { margin: 0.15rem 0 0; color: var(--ink-500); font-size: 0.85rem; }
    .controls { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
    .seg-toggle { display: inline-flex; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; }
    .seg-toggle button { border: none; background: #fff; padding: 0.38rem 0.75rem; font-size: 0.82rem; font-weight: 600; color: var(--ink-600); cursor: pointer; }
    .seg-toggle button.active { background: var(--plum-800); color: #fff; }
    .kpi-row { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 0.75rem; }
    .kpi-card { background: #fff; border: 1px solid var(--border); border-radius: var(--radius-md); padding: 0.8rem 0.95rem; display: flex; flex-direction: column; gap: 0.16rem; }
    .kpi-label { font-size: 0.72rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.03em; color: var(--ink-500); }
    .kpi-val { font-size: 1.3rem; font-weight: 700; color: var(--plum-900); }
    .kpi-sub { font-size: 0.76rem; color: var(--ink-500); }
    .kpi-green { color: #1f7a3d; }
    .kpi-copper { color: var(--copper-600); }
    .kpi-red { color: #b42318; }
    .grid-wide { display: grid; grid-template-columns: 1.45fr 1fr; gap: 1rem; }
    .grid-2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem; }
    .movers-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.85rem; }
    .mover-head { margin: 0 0 0.45rem; font-size: 0.8rem; text-transform: uppercase; letter-spacing: 0.03em; }
    .mover-head.up { color: #1f7a3d; }
    .mover-head.down { color: #b42318; }
    .mover-row { display: flex; justify-content: space-between; align-items: center; padding: 0.28rem 0; border-bottom: 1px solid var(--border); font-size: 0.82rem; gap: 0.4rem; }
    .muted { color: var(--ink-500); font-weight: 400; }
    .empty { color: var(--ink-500); font-size: 0.84rem; margin: 0.35rem 0; }
    .table-wrap { max-height: 290px; overflow: auto; }
    .data-table th, .data-table td { padding: 0.4rem 0.5rem; font-size: 0.82rem; }
    @media (max-width: 1120px) {
      .kpi-row { grid-template-columns: repeat(2, minmax(0, 1fr)); }
      .grid-wide, .grid-2, .movers-grid { grid-template-columns: 1fr; }
    }
  `,
})
export class DashboardComponent implements OnInit {
  private readonly api = inject(TauriApiService);
  private readonly state = inject(AppStateService);

  readonly isTeacherRole = computed(() => this.state.user()?.role === 'teacher');
  readonly activeView = signal<'admin' | 'teacher'>('admin');
  readonly loading = signal(true);
  readonly error = signal<string | null>(null);

  readonly adminData = signal<AdminDashboardView | null>(null);
  readonly teacherData = signal<TeacherDashboardView | null>(null);
  readonly selectedTermId = signal<number | null>(null);
  readonly selectedTeacherId = signal<number | null>(null);

  readonly termOptions = computed(() =>
    this.adminData()?.terms ?? this.teacherData()?.terms ?? []
  );
  readonly teacherOptions = computed(() =>
    this.adminData()?.teachers ?? this.teacherData()?.teachers ?? []
  );

  readonly adminHeatmapOpt = computed<EChartsOption>(() => {
    const ad = this.adminData();
    return this.buildHeatmapOption(
      ad?.heatmap_dates ?? [],
      ad?.heatmap_classes ?? [],
      ad?.heatmap_cells ?? []
    );
  });

  readonly teacherHeatmapOpt = computed<EChartsOption>(() => {
    const td = this.teacherData();
    return this.buildHeatmapOption(
      td?.heatmap_dates ?? [],
      td?.heatmap_classes ?? [],
      td?.heatmap_cells ?? []
    );
  });

  readonly adminWeeklyOpt = computed<EChartsOption>(() => {
    const pts = this.adminData()?.weekly_attendance ?? [];
    return {
      tooltip: { trigger: 'axis' },
      grid: { left: 42, right: 16, top: 20, bottom: 32 },
      xAxis: { type: 'category', data: pts.map((p) => p.label) },
      yAxis: { type: 'value', min: 50, max: 100, axisLabel: { formatter: '{value}%' } },
      series: [
        {
          name: 'Attendance %',
          type: 'line',
          smooth: true,
          data: pts.map((p) => p.pct),
          lineStyle: { color: PLUM, width: 3 },
          itemStyle: { color: COPPER },
          areaStyle: { color: 'rgba(62, 35, 83, 0.12)' },
        },
      ],
    };
  });

  readonly adminLeaderboardOpt = computed<EChartsOption>(() => {
    const rows = [...(this.adminData()?.class_leaderboard ?? [])].reverse();
    return {
      tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
      grid: { left: 64, right: 24, top: 12, bottom: 26 },
      xAxis: { type: 'value', min: 0, max: 100, axisLabel: { formatter: '{value}%' } },
      yAxis: { type: 'category', data: rows.map((r) => r.code) },
      series: [
        {
          name: 'Term Avg',
          type: 'bar',
          data: rows.map((r) => Number((r.term_average ?? 0).toFixed(1))),
          itemStyle: { color: PLUM, borderRadius: [0, 4, 4, 0] },
          label: { show: true, position: 'right', formatter: '{c}%', fontSize: 10 },
        },
      ],
    };
  });

  readonly adminFeesOpt = computed<EChartsOption>(() => {
    const ad = this.adminData();
    const rows = ad?.class_leaderboard ?? [];
    const sym = ad?.currency_symbol ?? '';
    return {
      tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
      legend: { bottom: 0 },
      grid: { left: 56, right: 16, top: 18, bottom: 48 },
      xAxis: { type: 'category', data: rows.map((r) => r.code), axisLabel: { rotate: 30 } },
      yAxis: { type: 'value', axisLabel: { formatter: (v: number) => `${sym}${v}` } },
      series: [
        {
          name: 'Collected',
          type: 'bar',
          stack: 'fees',
          data: rows.map((r) => r.paid_minor / 100),
          itemStyle: { color: GREEN },
        },
        {
          name: 'Balance',
          type: 'bar',
          stack: 'fees',
          data: rows.map((r) => r.balance_minor / 100),
          itemStyle: { color: COPPER },
        },
      ],
    };
  });

  readonly teacherSubjectOpt = computed<EChartsOption>(() => {
    const rows = this.teacherData()?.subject_performance ?? [];
    return {
      tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
      legend: { bottom: 0 },
      grid: { left: 42, right: 16, top: 18, bottom: 48 },
      xAxis: { type: 'category', data: rows.map((r) => r.subject_name), axisLabel: { rotate: 20 } },
      yAxis: { type: 'value', min: 0, max: 100, axisLabel: { formatter: '{value}%' } },
      series: [
        { name: 'My Classes', type: 'bar', data: rows.map((r) => r.my_avg ?? 0), itemStyle: { color: PLUM } },
        { name: 'School Avg', type: 'bar', data: rows.map((r) => r.school_avg ?? 0), itemStyle: { color: COPPER_SOFT } },
      ],
    };
  });

  readonly teacherWeeklyOpt = computed<EChartsOption>(() => {
    const td = this.teacherData();
    const labels = td?.week_labels ?? [];
    const series = (td?.weekly_attendance_by_class ?? []).map((s, idx) => ({
      name: s.class_code,
      type: 'line' as const,
      smooth: true,
      data: s.points,
      lineStyle: { width: 2.5, color: PALETTE[idx % PALETTE.length] },
      itemStyle: { color: PALETTE[idx % PALETTE.length] },
    }));
    return {
      tooltip: { trigger: 'axis' },
      legend: { bottom: 0 },
      grid: { left: 42, right: 16, top: 18, bottom: 46 },
      xAxis: { type: 'category', data: labels },
      yAxis: { type: 'value', min: 50, max: 100, axisLabel: { formatter: '{value}%' } },
      series,
    };
  });

  async ngOnInit(): Promise<void> {
    if (this.isTeacherRole()) {
      this.activeView.set('teacher');
    }
    await this.refresh();
  }

  async switchView(view: 'admin' | 'teacher'): Promise<void> {
    if (this.activeView() === view) return;
    this.activeView.set(view);
    await this.refresh();
  }

  async onTermChange(termId: number): Promise<void> {
    this.selectedTermId.set(termId);
    await this.refresh();
  }

  async onTeacherChange(teacherId: number): Promise<void> {
    this.selectedTeacherId.set(teacherId);
    await this.refresh();
  }

  async refresh(): Promise<void> {
    this.loading.set(true);
    this.error.set(null);
    try {
      if (this.activeView() === 'admin') {
        const ad = await this.api.dashboardAdminGet(this.selectedTermId());
        this.adminData.set(ad);
        if (this.selectedTermId() == null) this.selectedTermId.set(ad.term_id);
      } else {
        const td = await this.api.dashboardTeacherGet(
          this.selectedTermId(),
          this.isTeacherRole() ? null : this.selectedTeacherId()
        );
        this.teacherData.set(td);
        if (this.selectedTermId() == null) this.selectedTermId.set(td.term_id);
        if (this.selectedTeacherId() == null) this.selectedTeacherId.set(td.teacher_id);
      }
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.loading.set(false);
    }
  }

  gradeSpreadOpt(spread: GradeBandCount[]): EChartsOption {
    return {
      tooltip: { trigger: 'item', formatter: '{b}: {c} ({d}%)' },
      legend: { bottom: 0 },
      series: [
        {
          name: 'Grade Bands',
          type: 'pie',
          radius: ['42%', '70%'],
          center: ['50%', '44%'],
          data: spread.map((b, i) => ({
            name: `${b.letter} (${b.meaning})`,
            value: b.count,
            itemStyle: { color: [GREEN, PLUM_MID, COPPER_SOFT, COPPER, RED][i % 5] },
          })),
        },
      ],
    };
  }

  private buildHeatmapOption(dates: string[], classes: string[], cells: HeatmapCell[]): EChartsOption {
    const data = cells.map((c) => [
      c.date_idx,
      c.class_idx,
      c.status === 'holiday' ? -2 : c.status === 'not_taken' ? -1 : Math.round((c.pct ?? 0) * 10) / 10,
    ]);
    return {
      tooltip: {
        position: 'top',
        formatter: (params: unknown) => {
          const p = params as { data: [number, number, number] };
          const [di, ci, val] = p.data;
          const label = `${classes[ci] ?? ''} · ${dates[di] ?? ''}`;
          if (val === -2) return `${label}: Holiday`;
          if (val === -1) return `${label}: Not taken`;
          return `${label}: ${val}% present`;
        },
      },
      grid: { left: 56, right: 14, top: 10, bottom: 48 },
      xAxis: { type: 'category', data: dates, axisLabel: { rotate: 40, fontSize: 10 } },
      yAxis: { type: 'category', data: classes, axisLabel: { fontSize: 10 } },
      visualMap: {
        type: 'piecewise',
        show: false,
        pieces: [
          { value: -2, color: '#E4DFEC' },
          { value: -1, color: '#FADEDE' },
          { min: 0, max: 80, color: '#E07A5F' },
          { min: 80, max: 90, color: COPPER_SOFT },
          { min: 90, max: 96, color: '#7FC29B' },
          { min: 96, max: 100, color: GREEN },
        ],
      },
      series: [{ type: 'heatmap', data, itemStyle: { borderColor: '#fff', borderWidth: 1 } }],
    };
  }

  pct(v: number | null | undefined): string {
    return v == null ? '—' : `${(v * 100).toFixed(1)}%`;
  }

  num(v: number | null | undefined): string {
    return v == null ? '—' : v.toFixed(1);
  }

  money(minor: number, sym: string, dec: number): string {
    return `${sym}${(minor / 100).toLocaleString(undefined, {
      minimumFractionDigits: dec,
      maximumFractionDigits: dec,
    })}`;
  }
}
