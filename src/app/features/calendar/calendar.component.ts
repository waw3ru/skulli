import { Component, OnInit, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Router } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import { AcademicYearDto, CalendarMonthView } from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-calendar',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>School Calendar</h1>
          <p class="subtitle">Terms, key dates, holidays, and month view. Use <code>&#123;overdue&#125;</code> in key dates for live counts.</p>
        </div>
        <div class="head-actions">
          <select [(ngModel)]="selectedYearId" (change)="loadMonth()" aria-label="Academic year" class="ctrl-sel">
            @for (y of years(); track y.id) {
              <option [ngValue]="y.id">{{ y.name }}</option>
            }
          </select>
          <button type="button" class="btn btn-secondary btn-sm" (click)="stepMonth(-1)">‹ Prev</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="goTodayMonth()">This Month</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="stepMonth(1)">Next ›</button>
        </div>
      </div>

      @if (error()) { <div class="banner banner-error" role="alert">{{ error() }}</div> }
      @if (notice()) { <div class="banner banner-success" role="status">{{ notice() }}</div> }

      @if (view(); as v) {
        <div class="cal-layout">
          <div class="stack">
            <section class="card">
              <h2>Terms ({{ v.academic_year_name }})</h2>
              <div class="table-wrapper" tabindex="0" role="region" aria-label="Terms">
                <table class="data-table">
                  <thead><tr><th>Term</th><th>Starts</th><th>Ends</th><th>Fees Due</th><th></th></tr></thead>
                  <tbody>
                    @for (t of v.terms; track t.id) {
                      <tr>
                        <th>{{ t.name }}</th>
                        <td>{{ t.start_date }}</td>
                        <td>{{ t.end_date }}</td>
                        <td>{{ t.fees_due_date || '—' }}</td>
                        <td class="num">
                          @if (v.current_term_id === t.id) {
                            <span class="badge badge-green">Current</span>
                          } @else if (canEdit()) {
                            <button type="button" class="btn btn-secondary btn-sm" (click)="setCurrentTerm(t.id)">Set Current</button>
                          }
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            </section>

            <section class="card">
              <h2>Holidays (not school days)</h2>
              @if (canEdit()) {
                <form class="inline-form" (ngSubmit)="addHoliday()">
                  <input name="h_name" [(ngModel)]="holidayForm.name" placeholder="Holiday name" required />
                  <input name="h_type" [(ngModel)]="holidayForm.holiday_type" placeholder="Type" />
                  <input name="h_date" type="date" [(ngModel)]="holidayForm.date" required />
                  <button type="submit" class="btn btn-primary btn-sm">Add</button>
                </form>
              }
              <div class="table-wrapper" tabindex="0" role="region" aria-label="Holidays">
                <table class="data-table">
                  <thead><tr><th>Holiday</th><th>Type</th><th>Date</th><th></th></tr></thead>
                  <tbody>
                    @for (h of v.holidays; track h.id) {
                      <tr>
                        <th>{{ h.name }}</th>
                        <td>{{ h.holiday_type }}</td>
                        <td>{{ h.date }}</td>
                        <td class="num">
                          @if (canEdit()) {
                            <button type="button" class="btn btn-secondary btn-sm" (click)="deleteHoliday(h.id)">Remove</button>
                          }
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            </section>

            <section class="card">
              <h2>Key Dates</h2>
              @if (canEdit()) {
                <form class="inline-form" (ngSubmit)="addKeyDate()">
                  <input name="k_label" [(ngModel)]="keyDateForm.label" placeholder="Label (supports {overdue})" required class="span-2" />
                  <input name="k_date" type="date" [(ngModel)]="keyDateForm.date" required />
                  <button type="submit" class="btn btn-primary btn-sm">Add</button>
                </form>
              }
              <div class="table-wrapper" tabindex="0" role="region" aria-label="Key dates">
                <table class="data-table">
                  <thead><tr><th>Key date</th><th>Date</th><th></th></tr></thead>
                  <tbody>
                    @for (k of v.key_dates; track k.id) {
                      <tr>
                        <th>{{ k.label }}</th>
                        <td>{{ k.date }}</td>
                        <td class="num">
                          @if (canEdit()) {
                            <button type="button" class="btn btn-secondary btn-sm" (click)="deleteKeyDate(k.id)">Remove</button>
                          }
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            </section>
          </div>

          <div class="stack">
            <section class="card">
              <div class="month-head">
                <h2>{{ monthTitle() }}</h2>
                <span class="hint">{{ v.school_days_in_month }} school days · {{ v.holidays_in_month }} holidays</span>
              </div>
              <div class="cal-grid">
                @for (dow of weekdays; track dow) {
                  <div class="cal-dow">{{ dow }}</div>
                }
                @for (cell of v.cells; track cell.date) {
                  <div
                    class="cal-cell"
                    [class.clickable]="!cell.is_weekend"
                    [class.out-month]="!cell.in_month"
                    [class.shaded]="cell.is_weekend || !cell.in_term"
                    [class.holiday]="cell.is_holiday"
                    [class.today]="cell.is_today"
                    (click)="openDate(cell)"
                  >
                    <div class="day-num">{{ cell.day }}</div>
                    @for (ev of cell.events.slice(0, 2); track ev.label + ev.date) {
                      <div class="day-ev" [attr.data-kind]="ev.kind">{{ ev.label }}</div>
                    }
                  </div>
                }
              </div>
            </section>

            <section class="card">
              <h2>In This Month ({{ v.month_events.length }})</h2>
              @if (!v.month_events.length) {
                <p class="hint">Nothing scheduled this month.</p>
              } @else {
                <ul class="ev-list">
                  @for (ev of v.month_events; track ev.date + ev.label) {
                    <li>
                      <span class="ev-date">{{ ev.date }}</span>
                      <span class="ev-label" [attr.data-kind]="ev.kind">{{ ev.label }}</span>
                      <span class="badge badge-muted">{{ ev.detail }}</span>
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
    .page { display: flex; flex-direction: column; gap: 0.85rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.6rem; font-size: 1.02rem; color: var(--plum-900); }
    .subtitle { margin: 0.1rem 0 0; color: var(--ink-500); font-size: 0.85rem; }
    .head-actions { display: flex; gap: 0.4rem; align-items: center; }
    .ctrl-sel { min-height: 30px; padding: 0.2rem 0.45rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); }

    .cal-layout { display: grid; grid-template-columns: 1fr 1.1fr; gap: 0.9rem; align-items: start; }
    .stack { display: flex; flex-direction: column; gap: 0.9rem; }

    .inline-form { display: grid; grid-template-columns: 1.2fr 1fr 1fr auto; gap: 0.35rem; margin-bottom: 0.6rem; }
    .inline-form .span-2 { grid-column: span 2; }
    .inline-form input { min-height: 32px; padding: 0.25rem 0.45rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); font-size: 0.82rem; }

    .month-head { display: flex; align-items: baseline; justify-content: space-between; }
    .month-head h2 { margin-bottom: 0.5rem; }

    .cal-grid { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 3px; }
    .cal-dow { text-align: center; font-size: 0.72rem; font-weight: 700; color: var(--ink-500); padding-bottom: 0.2rem; }
    .cal-cell { min-height: 62px; border: 1px solid var(--border); border-radius: 5px; padding: 0.25rem; background: #fff; display: flex; flex-direction: column; gap: 0.15rem; }
    .cal-cell.clickable { cursor: pointer; }
    .cal-cell.clickable:hover { border-color: var(--plum-600); }
    .cal-cell.shaded { background: var(--plum-50); color: var(--ink-500); }
    .cal-cell.holiday { background: var(--copper-100); border-color: var(--copper-300); color: var(--copper-600); }
    .cal-cell.out-month { opacity: 0.4; }
    .cal-cell.today .day-num { display: inline-grid; place-items: center; width: 22px; height: 22px; border-radius: 999px; background: var(--plum-800); color: #fff; }
    .day-num { font-size: 0.78rem; font-weight: 700; }
    .day-ev { font-size: 0.65rem; line-height: 1.15; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--plum-800); }
    .day-ev[data-kind='holiday'] { color: var(--copper-600); font-weight: 700; }
    .day-ev[data-kind='term'] { color: var(--green-700); font-weight: 700; }

    .ev-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.4rem; }
    .ev-list li { display: grid; grid-template-columns: 95px 1fr auto; gap: 0.5rem; align-items: center; font-size: 0.85rem; }
    .ev-date { font-variant-numeric: tabular-nums; color: var(--ink-500); font-weight: 600; }
    .ev-label[data-kind='holiday'] { color: var(--copper-600); font-weight: 600; }
    .ev-label[data-kind='term'] { color: var(--green-700); font-weight: 600; }
    .hint { font-size: 0.8rem; color: var(--ink-500); }
  `,
})
export class CalendarComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly router = inject(Router);

  readonly years = signal<AcademicYearDto[]>([]);
  readonly view = signal<CalendarMonthView | null>(null);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);

  selectedYearId: number | null = null;
  curYear = 2026;
  curMonth = 11;

  holidayForm = { name: '', holiday_type: 'Public holiday', date: '' };
  keyDateForm = { label: '', date: '' };

  readonly weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

  readonly canEdit = computed(() => {
    const r = this.state.user()?.role;
    return r === 'admin' || r === 'office';
  });

  readonly monthTitle = computed(() => {
    const d = new Date(this.curYear, this.curMonth - 1, 1);
    return d.toLocaleString(undefined, { month: 'long', year: 'numeric' });
  });

  async ngOnInit(): Promise<void> {
    const today = this.state.clock()?.today;
    if (today) {
      const [y, m] = today.split('-').map(Number);
      if (y && m) {
        this.curYear = y;
        this.curMonth = m;
      }
    }
    try {
      const years = await this.api.academicYearsList();
      this.years.set(years);
      this.selectedYearId = years.find((y) => y.is_current)?.id ?? years[0]?.id ?? null;
      await this.loadMonth();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadMonth(): Promise<void> {
    this.error.set(null);
    try {
      const v = await this.api.calendarGetMonth(this.curYear, this.curMonth, this.selectedYearId);
      this.view.set(v);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async stepMonth(delta: number): Promise<void> {
    let m = this.curMonth + delta;
    let y = this.curYear;
    if (m < 1) { m = 12; y -= 1; }
    if (m > 12) { m = 1; y += 1; }
    this.curYear = y;
    this.curMonth = m;
    await this.loadMonth();
  }

  async goTodayMonth(): Promise<void> {
    const today = this.state.clock()?.today;
    if (today) {
      const [y, m] = today.split('-').map(Number);
      this.curYear = y;
      this.curMonth = m;
    }
    await this.loadMonth();
  }

  async setCurrentTerm(termId: number): Promise<void> {
    try {
      await this.api.termSetCurrent(termId);
      await this.loadMonth();
      await this.state.refreshShell();
      this.notice.set('Current term updated.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async addHoliday(): Promise<void> {
    const ayId = this.view()?.academic_year_id;
    if (!ayId) return;
    try {
      await this.api.holidaySave({ academic_year_id: ayId, ...this.holidayForm });
      this.holidayForm = { name: '', holiday_type: 'Public holiday', date: '' };
      await this.loadMonth();
      this.notice.set('Holiday added.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async deleteHoliday(id: number): Promise<void> {
    try {
      await this.api.holidayDelete(id);
      await this.loadMonth();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async addKeyDate(): Promise<void> {
    const ayId = this.view()?.academic_year_id;
    if (!ayId) return;
    try {
      await this.api.keyDateSave({ academic_year_id: ayId, ...this.keyDateForm });
      this.keyDateForm = { label: '', date: '' };
      await this.loadMonth();
      this.notice.set('Key date added.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async deleteKeyDate(id: number): Promise<void> {
    try {
      await this.api.keyDateDelete(id);
      await this.loadMonth();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  openDate(cell: { date: string; is_weekend: boolean }): void {
    if (cell.is_weekend) return;
    void this.router.navigate(['/attendance'], { queryParams: { date: cell.date } });
  }
}
