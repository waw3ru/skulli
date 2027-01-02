import { Component, OnInit, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import { TodayOverview } from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-today',
  standalone: true,
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Today</h1>
          @if (ov(); as o) {
            <p class="subtitle">
              {{ o.today }} · {{ o.term_name }}
              @if (o.school_day_number) { · day {{ o.school_day_number }} }
              @if (o.holiday_name) { · <strong>Holiday: {{ o.holiday_name }}</strong> }
            </p>
          }
        </div>
        @if (ov(); as o) {
          <div class="head-stats">
            <span class="badge badge-plum">{{ o.registers_taken_today }} of {{ o.total_classes }} registers taken</span>
            @if (o.enrolled_today > 0) {
              <span class="badge badge-green">
                {{ o.present_today }} of {{ o.enrolled_today }} present
                ({{ ((o.present_today / o.enrolled_today) * 100).toFixed(1) }}%)
              </span>
            }
          </div>
        }
      </div>

      @if (error()) { <div class="banner banner-error" role="alert">{{ error() }}</div> }

      @if (ov(); as o) {
        <div class="today-grid">
          <!-- Left: Class cards + weekly chart -->
          <div class="stack">
            <section class="card">
              <div class="sec-head">
                <h2>All Classes Today</h2>
                <span class="hint">{{ o.registers_taken_today }} / {{ o.total_classes }}</span>
              </div>
              <div class="class-cards">
                @for (c of o.class_cards; track c.class_id) {
                  <button
                    type="button"
                    class="cls-card"
                    [class.not-taken]="!c.taken_today"
                    [class.selected]="o.register?.class_id === c.class_id"
                    (click)="selectClass(c.class_id)"
                  >
                    <div class="cls-top">
                      <strong>{{ c.class_label }}</strong>
                      <span class="cls-pct" [class.bad]="c.below_risk" [class.warn]="!c.taken_today">
                        @if (c.taken_today && c.pct !== null) {
                          {{ (c.pct * 100).toFixed(0) }}%
                        } @else {
                          not taken
                        }
                      </span>
                    </div>
                    <div class="cls-sub">
                      {{ c.teacher_name || '—' }} ·
                      @if (c.taken_today) { {{ c.present_count }}/{{ c.enrolled_count }} in }
                      @else { {{ c.enrolled_count || 'tap to take' }} }
                    </div>
                    @if (c.taken_today && c.pct !== null) {
                      <div class="mini-bar">
                        <div class="mini-fill" [class.bad]="c.below_risk" [style.width.%]="c.pct * 100"></div>
                      </div>
                    }
                  </button>
                }
              </div>
            </section>

            <section class="card">
              <div class="sec-head">
                <h2>Attendance by Week</h2>
                <span class="hint">{{ o.term_name }}</span>
              </div>
              @if (!o.weekly_attendance.length) {
                <p class="hint">No registers taken yet this term.</p>
              } @else {
                <div class="week-chart">
                  @for (w of o.weekly_attendance; track w.label) {
                    <div class="wk-col">
                      <span class="wk-val">{{ w.pct.toFixed(0) }}%</span>
                      <div class="wk-track">
                        <div class="wk-fill" [style.height.%]="w.pct" [class.low]="w.pct < o.risk_attendance * 100"></div>
                      </div>
                      <span class="wk-lbl">{{ w.label }}</span>
                    </div>
                  }
                </div>
              }
            </section>
          </div>

          <!-- Middle: Morning Register (click saves immediately) -->
          <section class="card reg-pane">
            @if (o.register; as r) {
              <div class="sec-head">
                <div>
                  <h2>Morning Register · {{ r.class_label }}</h2>
                  <p class="hint">
                    @if (savedMsg()) {
                      <strong class="saved-txt">{{ savedMsg() }}</strong>
                    } @else if (r.taken) {
                      {{ r.present_count }} of {{ r.enrolled_count }} in ·
                      {{ r.enrolled_count ? ((r.present_count / r.enrolled_count) * 100).toFixed(0) : 0 }}%
                    } @else {
                      Not taken yet · click a letter to mark and save
                    }
                  </p>
                </div>
                <button type="button" class="btn btn-secondary btn-sm" (click)="openAttendance(r.class_id)">
                  Notes / History ›
                </button>
              </div>

              <div class="table-wrapper reg-scroll" tabindex="0" role="region" aria-label="Morning register">
                <table class="data-table">
                  <thead>
                    <tr>
                      <th>Learner</th>
                      <th>Today</th>
                      <th>Last 5</th>
                      <th class="num">Term</th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (row of r.rows; track row.learner_id) {
                      <tr>
                        <th>{{ row.full_name }}</th>
                        <td>
                          <div class="mark-group" role="group" [attr.aria-label]="'Mark for ' + row.full_name">
                            @for (ltr of marks; track ltr) {
                              <button
                                type="button"
                                class="mark-btn"
                                [attr.data-mark]="ltr"
                                [class.active]="row.mark === ltr"
                                (click)="clickMark(r.class_id, row.learner_id, ltr)"
                              >
                                {{ ltr }}
                              </button>
                            }
                          </div>
                        </td>
                        <td>
                          <div class="strip">
                            @for (m of row.last_5; track $index) {
                              <span class="dot" [attr.data-mark]="m">{{ m === 'P' ? '✓' : m }}</span>
                            }
                          </div>
                        </td>
                        <td class="num">
                          {{ row.term_attendance_pct !== null ? (row.term_attendance_pct * 100).toFixed(0) + '%' : '-' }}
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
              <p class="hint legend">P present · A absent · L late · E excused · saves automatically on click</p>
            } @else {
              <p class="hint">No classes available.</p>
            }
          </section>

          <!-- Right: Students at Risk + Learner Card + Coming Up -->
          <div class="stack">
            <section class="card risk-card">
              <div class="risk-head">
                <span class="eyebrow">STUDENTS AT RISK · WHOLE SCHOOL</span>
                <strong>{{ o.at_risk_count }} {{ o.at_risk_count === 1 ? 'learner needs' : 'learners need' }} help</strong>
                <span class="risk-sub">
                  2+ flags: attendance &lt; {{ (o.risk_attendance * 100).toFixed(0) }}% · avg down {{ o.risk_drop }}+
                  @if (o.use_fees) { · fees overdue }
                </span>
              </div>

              @if (!o.at_risk_learners.length) {
                <p class="hint pad">No learners currently have 2 or more risk flags.</p>
              } @else {
                <div class="risk-list">
                  @for (a of o.at_risk_learners; track a.learner_id) {
                    <button
                      type="button"
                      class="risk-row"
                      [class.selected]="o.selected_learner_card?.learner_id === a.learner_id"
                      (click)="selectLearner(a.learner_id)"
                    >
                      <span class="rk-name">{{ a.first_name }} <small>{{ a.class_code }}</small></span>
                      <span class="pill" [class.bad]="a.attendance_pct !== null && a.attendance_pct < o.risk_attendance">
                        {{ a.attendance_pct !== null ? (a.attendance_pct * 100).toFixed(0) + '%' : '-' }}
                      </span>
                      <span class="pill" [class.bad]="a.avg_change !== null && a.avg_change <= -o.risk_drop">
                        {{ a.avg_change !== null ? (a.avg_change < 0 ? '▼' : '▲') + Math.abs(a.avg_change).toFixed(1) : '-' }}
                      </span>
                      <span class="pill flag">{{ a.flags }}/{{ a.flag_max }}</span>
                    </button>
                  }
                </div>
              }
              <div class="risk-foot">
                + {{ o.watch_list_count }} on the watch list with 1 flag
                @if (o.watch_in_selected_class) { ({{ o.watch_in_selected_class }} in selected class) }
              </div>
            </section>

            @if (o.selected_learner_card; as lc) {
              <section class="card lc-card">
                <div class="lc-head">
                  <div>
                    <strong>{{ lc.full_name }}</strong>
                    <span class="hint"> · {{ lc.class_label }} · {{ lc.learner_no }}</span>
                  </div>
                  <button type="button" class="btn btn-secondary btn-sm" (click)="openLearner(lc.learner_id)">Open</button>
                </div>
                <p class="hint">
                  Guardian: {{ lc.guardian_name || '—' }}
                  @if (lc.guardian_relationship) { ({{ lc.guardian_relationship.toLowerCase() }}) }
                  @if (lc.guardian_phone) { · {{ lc.guardian_phone }} }
                </p>
                <div class="lc-kpis">
                  <div>
                    <span>ATTENDANCE</span>
                    <strong>{{ lc.days_present }} / {{ lc.registers_taken }}</strong>
                    <small>
                      {{ lc.attendance_pct !== null ? (lc.attendance_pct * 100).toFixed(1) + '%' : '-' }}
                      @if (lc.absent_today) { · absent today }
                    </small>
                  </div>
                  <div>
                    <span>TERM AVG</span>
                    <strong>{{ lc.term_average !== null ? lc.term_average.toFixed(1) + '%' : 'no marks' }}</strong>
                    @if (lc.avg_change !== null) {
                      <small>{{ lc.avg_change < 0 ? '▼' : '▲' }} {{ Math.abs(lc.avg_change).toFixed(1) }}</small>
                    }
                  </div>
                  <div>
                    <span>FEES</span>
                    <strong>{{ lc.overdue_minor > 0 ? formatMoney(lc.overdue_minor) : (lc.balance_minor > 0 ? formatMoney(lc.balance_minor) : 'Paid') }}</strong>
                    <small>{{ lc.fee_status }}</small>
                  </div>
                </div>
              </section>
            }

            <section class="card">
              <h2>Coming Up</h2>
              @if (!o.coming_up.length) {
                <p class="hint">No upcoming key dates or holidays.</p>
              } @else {
                <ul class="coming-list">
                  @for (c of o.coming_up; track c.date + c.label) {
                    <li>
                      <span class="coming-date">{{ c.date }}</span>
                      <span class="coming-lbl" [class.hol]="c.kind === 'holiday'">{{ c.label }}</span>
                    </li>
                  }
                </ul>
              }
            </section>
          </div>
        </div>
      }
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 0.75rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    h2 { margin: 0; font-size: 0.96rem; color: var(--plum-900); }
    .subtitle { margin: 0.1rem 0 0; font-size: 0.85rem; color: var(--ink-500); }
    .head-stats { display: flex; gap: 0.45rem; }
    .today-grid { display: grid; grid-template-columns: 1fr 1.15fr 1fr; gap: 0.8rem; align-items: start; }
    .stack { display: flex; flex-direction: column; gap: 0.8rem; }
    .sec-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 0.55rem; gap: 0.5rem; }
    .class-cards { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.4rem; }
    .cls-card { text-align: left; background: #fff; border: 1px solid var(--plum-200); border-radius: 8px; padding: 0.45rem 0.55rem; cursor: pointer; display: flex; flex-direction: column; gap: 0.15rem; }
    .cls-card.not-taken { background: #fff6e0; border-color: #e6c675; }
    .cls-card.selected { border: 2px solid var(--plum-600); }
    .cls-top { display: flex; justify-content: space-between; font-size: 0.84rem; color: var(--plum-900); }
    .cls-pct { font-weight: 700; color: var(--green-700); }
    .cls-pct.bad { color: var(--red-700); }
    .cls-pct.warn { color: var(--copper-600); font-size: 0.72rem; }
    .cls-sub { font-size: 0.72rem; color: var(--ink-500); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .mini-bar { height: 3px; background: var(--plum-50); border-radius: 2px; overflow: hidden; margin-top: 0.1rem; }
    .mini-fill { height: 100%; background: var(--green-700); }
    .mini-fill.bad { background: var(--red-700); }
    .week-chart { display: flex; align-items: flex-end; gap: 0.35rem; height: 96px; }
    .wk-col { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 0.15rem; }
    .wk-val { font-size: 0.62rem; color: var(--ink-600); font-weight: 600; }
    .wk-track { width: 100%; height: 64px; background: var(--plum-50); border-radius: 3px; display: flex; align-items: flex-end; overflow: hidden; }
    .wk-fill { width: 100%; background: var(--plum-700); }
    .wk-fill.low { background: var(--copper-500); }
    .wk-lbl { font-size: 0.66rem; color: var(--ink-500); }
    .reg-pane { display: flex; flex-direction: column; gap: 0.5rem; }
    .reg-scroll { max-height: 66vh; }
    .saved-txt { color: var(--green-700); }
    .mark-group { display: inline-flex; gap: 2px; }
    .mark-btn { width: 24px; height: 24px; border: 1px solid var(--border); background: #fff; border-radius: 4px; font-size: 0.72rem; font-weight: 700; cursor: pointer; padding: 0; }
    .mark-btn.active[data-mark='P'] { background: var(--green-700); color: #fff; border-color: var(--green-700); }
    .mark-btn.active[data-mark='A'] { background: var(--red-700); color: #fff; border-color: var(--red-700); }
    .mark-btn.active[data-mark='L'] { background: #d99a1e; color: #fff; border-color: #d99a1e; }
    .mark-btn.active[data-mark='E'] { background: #7a6f80; color: #fff; border-color: #7a6f80; }
    .strip { display: inline-flex; gap: 2px; }
    .dot { width: 18px; height: 18px; border-radius: 3px; font-size: 0.66rem; font-weight: 800; display: grid; place-items: center; background: var(--green-100); color: var(--green-700); }
    .dot[data-mark='A'] { background: var(--red-100); color: var(--red-700); }
    .dot[data-mark='L'] { background: var(--amber-100); color: var(--amber-700); }
    .dot[data-mark='E'] { background: #e8e4ec; color: var(--ink-600); }
    .risk-card { padding: 0; overflow: hidden; }
    .risk-head { background: var(--plum-900); color: #fff; padding: 0.75rem 0.9rem; display: flex; flex-direction: column; gap: 0.15rem; }
    .eyebrow { font-size: 0.66rem; font-weight: 800; letter-spacing: 0.05em; color: var(--copper-300); }
    .risk-head strong { font-size: 1.05rem; }
    .risk-sub { font-size: 0.72rem; color: #d6c8e0; }
    .risk-list { display: flex; flex-direction: column; }
    .risk-row { display: grid; grid-template-columns: 1fr auto auto auto; gap: 0.35rem; align-items: center; padding: 0.45rem 0.75rem; border: 0; border-bottom: 1px solid #efe9f4; background: #fff; text-align: left; cursor: pointer; font-size: 0.8rem; }
    .risk-row.selected { background: var(--plum-100); }
    .rk-name { font-weight: 700; color: var(--plum-900); }
    .rk-name small { font-weight: 400; color: var(--ink-500); }
    .pill { font-size: 0.7rem; padding: 0.1rem 0.35rem; border-radius: 4px; background: #f2eef5; color: var(--ink-600); font-weight: 600; }
    .pill.bad { background: var(--red-100); color: var(--red-700); }
    .pill.flag { background: var(--red-700); color: #fff; }
    .risk-foot { padding: 0.45rem 0.75rem; font-size: 0.75rem; color: var(--ink-500); background: var(--plum-50); }
    .pad { padding: 0.75rem; }
    .lc-head { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; margin-bottom: 0.2rem; }
    .lc-kpis { display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.45rem; margin-top: 0.55rem; }
    .lc-kpis > div { background: var(--plum-50); border: 1px solid var(--border); border-radius: 6px; padding: 0.4rem; display: flex; flex-direction: column; }
    .lc-kpis span { font-size: 0.64rem; font-weight: 700; color: var(--ink-500); }
    .lc-kpis strong { font-size: 0.92rem; color: var(--plum-900); }
    .lc-kpis small { font-size: 0.68rem; color: var(--ink-600); }
    .coming-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.4rem; font-size: 0.82rem; }
    .coming-list li { display: flex; gap: 0.6rem; }
    .coming-date { font-weight: 700; color: var(--plum-800); font-variant-numeric: tabular-nums; white-space: nowrap; }
    .coming-lbl.hol { color: var(--copper-600); font-weight: 600; }
    .hint { margin: 0; font-size: 0.78rem; color: var(--ink-500); }
    .legend { font-size: 0.74rem; }
  `,
})
export class TodayComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly router = inject(Router);
  readonly Math = Math;

  readonly ov = signal<TodayOverview | null>(null);
  readonly settings = signal<Record<string, string>>({});
  readonly error = signal<string | null>(null);
  readonly savedMsg = signal<string | null>(null);
  readonly marks: ('P' | 'A' | 'L' | 'E')[] = ['P', 'A', 'L', 'E'];

  private selClassId: number | null = null;
  private selLearnerId: number | null = null;

  async ngOnInit(): Promise<void> {
    try {
      this.settings.set(await this.api.settingsGetAll());
      await this.load();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async load(): Promise<void> {
    this.error.set(null);
    try {
      const data = await this.api.todayGetOverview(this.selClassId, this.selLearnerId);
      this.ov.set(data);
      this.selClassId = data.register?.class_id ?? null;
      this.selLearnerId = data.selected_learner_card?.learner_id ?? null;
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async selectClass(classId: number): Promise<void> {
    this.selClassId = classId;
    this.savedMsg.set(null);
    await this.load();
  }

  async selectLearner(learnerId: number): Promise<void> {
    this.selLearnerId = learnerId;
    await this.load();
  }

  async clickMark(classId: number, learnerId: number, mark: 'P' | 'A' | 'L' | 'E'): Promise<void> {
    this.error.set(null);
    try {
      await this.api.registerMarkSingleToday(classId, learnerId, mark);
      await this.load();
      await this.state.refreshShell();
      const r = this.ov()?.register;
      if (r) {
        this.savedMsg.set(`${r.present_count} of ${r.enrolled_count} in · saved`);
      }
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  openAttendance(classId: number): void {
    void this.router.navigate(['/attendance'], {
      queryParams: { classId, date: this.ov()?.today },
    });
  }

  openLearner(learnerId: number): void {
    void this.router.navigate(['/learners'], { queryParams: { id: learnerId } });
  }

  formatMoney(minor: number): string {
    const sym = this.settings()['currency_symbol'] || '$';
    const dec = Number(this.settings()['currency_decimals'] ?? '0');
    return `${sym}${(minor / 100).toLocaleString(undefined, {
      minimumFractionDigits: dec,
      maximumFractionDigits: dec,
    })}`;
  }
}
