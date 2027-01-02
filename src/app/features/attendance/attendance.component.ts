import { Component, ElementRef, OnInit, ViewChild, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { ActivatedRoute } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import { DateRegisterStatusList, RegisterLearnerRow, RegisterView } from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-attendance',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Attendance</h1>
          <p class="subtitle">Take or edit any class register, view last 5 days, and record absence notes.</p>
        </div>
        <div class="toolbar">
          <button type="button" class="btn btn-secondary btn-sm" (click)="requestStepDay(-1)">‹ Prev Day</button>
          <input
            type="date"
            [ngModel]="date()"
            (ngModelChange)="requestChangeDate($event)"
            aria-label="Register date"
            class="date-input"
          />
          <button type="button" class="btn btn-secondary btn-sm" (click)="requestToday()">Today</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="requestStepDay(1)">Next Day ›</button>
        </div>
      </div>

      @if (error()) { <div class="banner banner-error" role="alert">{{ error() }}</div> }
      @if (notice()) { <div class="banner banner-success" role="status">{{ notice() }}</div> }

      <div class="att-layout">
        <!-- Left: All classes register status on date -->
        <section class="card">
          <div class="sec-head">
            <h2>Registers on {{ date() }}</h2>
            @if (statusList(); as sl) {
              <span class="hint">{{ sl.taken_count }} of {{ sl.total_classes }} taken</span>
            }
          </div>
          @if (statusList()?.holiday_name; as h) {
            <div class="banner banner-warn">Holiday: {{ h }}</div>
          }
          <div class="table-wrapper" tabindex="0" role="region" aria-label="Class register statuses">
            <table class="data-table">
              <thead><tr><th>Class</th><th>Teacher</th><th>Status</th><th class="num">In</th></tr></thead>
              <tbody>
                @for (c of statusList()?.classes || []; track c.class_id) {
                  <tr
                    class="click-row"
                    [class.selected]="classId() === c.class_id"
                    (click)="requestChangeClass(c.class_id)"
                  >
                    <th>{{ c.class_label }}</th>
                    <td>{{ c.teacher_name || '—' }}</td>
                    <td>
                      @if (c.status === 'taken') {
                        <span class="badge badge-green">taken</span>
                      } @else if (c.status === 'holiday') {
                        <span class="badge badge-copper">holiday</span>
                      } @else if (c.status === 'weekend') {
                        <span class="badge badge-muted">weekend</span>
                      } @else {
                        <span class="badge badge-red">not taken</span>
                      }
                    </td>
                    <td class="num">
                      @if (c.status === 'taken') { {{ c.present_count }}/{{ c.enrolled_count }} } @else { — }
                    </td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
        </section>

        <!-- Right: Editable register with notes -->
        <section class="card">
          @if (reg(); as r) {
            <div class="sec-head">
              <div>
                <h2>{{ r.class_label }} · {{ r.date }}</h2>
                <p class="hint">
                  @if (dirty()) {
                    <span class="badge badge-copper">Unsaved changes</span>
                  } @else if (r.taken) {
                    {{ r.present_count }} of {{ r.enrolled_count }} present
                    @if (!r.late_counts_present) { · Late counted as absent }
                  } @else {
                    Not taken yet · {{ r.enrolled_count }} enrolled
                  }
                </p>
              </div>
              <button
                type="button"
                class="btn btn-primary btn-sm"
                [disabled]="saving()"
                (click)="onSaveClick()"
              >
                {{ saving() ? 'Saving…' : 'Save Register' }}
              </button>
            </div>

            <div class="table-wrapper reg-scroll" tabindex="0" role="region" aria-label="Attendance register grid">
              <table class="data-table">
                <thead>
                  <tr>
                    <th>Learner</th>
                    <th>Mark</th>
                    <th>Last 5</th>
                    <th class="num">Term %</th>
                    <th>Absence Note</th>
                  </tr>
                </thead>
                <tbody>
                  @for (row of rows(); track row.learner_id) {
                    <tr>
                      <th>{{ row.full_name }}</th>
                      <td>
                        <div class="mark-group">
                          @for (ltr of marks; track ltr) {
                            <button
                              type="button"
                              class="mark-btn"
                              [attr.data-mark]="ltr"
                              [class.active]="row.mark === ltr"
                              (click)="setMark(row.learner_id, ltr)"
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
                      <td>
                        <input
                          type="text"
                          class="note-input"
                          [ngModel]="row.note"
                          (ngModelChange)="setNote(row.learner_id, $event)"
                          placeholder="Optional note…"
                        />
                      </td>
                    </tr>
                  }
                </tbody>
              </table>
            </div>
          } @else {
            <p class="hint">Select a class to load its register.</p>
          }
        </section>
      </div>

      <!-- Unsaved changes dialog -->
      <dialog #unsavedDialog aria-labelledby="unsaved-title">
        <div class="dialog-body">
          <h1 id="unsaved-title">Unsaved register changes</h1>
          <p>You have changes that have not been saved. Leave without saving?</p>
          <div class="dialog-actions">
            <button type="button" class="btn btn-secondary" autofocus (click)="unsavedDialog.close()">Stay</button>
            <button type="button" class="btn btn-danger" (click)="confirmDiscard()">Discard & Switch</button>
          </div>
        </div>
      </dialog>

      <!-- Future/holiday confirmation dialog -->
      <dialog #warnSaveDialog aria-labelledby="warn-save-title">
        <div class="dialog-body">
          <h1 id="warn-save-title">Save register?</h1>
          <p>{{ warnSaveText() }}</p>
          <div class="dialog-actions">
            <button type="button" class="btn btn-secondary" autofocus (click)="warnSaveDialog.close()">Cancel</button>
            <button type="button" class="btn btn-primary" (click)="doSave()">Save Anyway</button>
          </div>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 0.85rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    h2 { margin: 0; font-size: 1rem; color: var(--plum-900); }
    .subtitle { margin: 0.1rem 0 0; font-size: 0.85rem; color: var(--ink-500); }
    .toolbar { display: flex; gap: 0.4rem; align-items: center; }
    .date-input { min-height: 30px; padding: 0.2rem 0.45rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); }
    .att-layout { display: grid; grid-template-columns: 0.85fr 1.35fr; gap: 0.9rem; align-items: start; }
    .sec-head { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; margin-bottom: 0.6rem; }
    .click-row { cursor: pointer; }
    .click-row.selected { background: var(--plum-100); }
    .reg-scroll { max-height: 66vh; }
    .mark-group { display: inline-flex; gap: 2px; }
    .mark-btn { width: 25px; height: 25px; border: 1px solid var(--border); background: #fff; border-radius: 4px; font-size: 0.72rem; font-weight: 700; cursor: pointer; padding: 0; }
    .mark-btn.active[data-mark='P'] { background: var(--green-700); color: #fff; border-color: var(--green-700); }
    .mark-btn.active[data-mark='A'] { background: var(--red-700); color: #fff; border-color: var(--red-700); }
    .mark-btn.active[data-mark='L'] { background: #d99a1e; color: #fff; border-color: #d99a1e; }
    .mark-btn.active[data-mark='E'] { background: #7a6f80; color: #fff; border-color: #7a6f80; }
    .strip { display: inline-flex; gap: 2px; }
    .dot { width: 18px; height: 18px; border-radius: 3px; font-size: 0.66rem; font-weight: 800; display: grid; place-items: center; background: var(--green-100); color: var(--green-700); }
    .dot[data-mark='A'] { background: var(--red-100); color: var(--red-700); }
    .dot[data-mark='L'] { background: var(--amber-100); color: var(--amber-700); }
    .dot[data-mark='E'] { background: #e8e4ec; color: var(--ink-600); }
    .note-input { width: 100%; min-width: 140px; min-height: 28px; padding: 0.15rem 0.4rem; border: 1px solid var(--border); border-radius: 4px; font-size: 0.8rem; }
    .hint { margin: 0; font-size: 0.78rem; color: var(--ink-500); }
    .dialog-body { padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
    .dialog-body h1 { font-size: 1.1rem; }
    .dialog-body p { margin: 0; color: var(--ink-600); }
    .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
  `,
})
export class AttendanceComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly route = inject(ActivatedRoute);

  @ViewChild('unsavedDialog') unsavedDialog?: ElementRef<HTMLDialogElement>;
  @ViewChild('warnSaveDialog') warnSaveDialog?: ElementRef<HTMLDialogElement>;

  readonly date = signal('');
  readonly classId = signal<number | null>(null);
  readonly statusList = signal<DateRegisterStatusList | null>(null);
  readonly reg = signal<RegisterView | null>(null);
  readonly rows = signal<RegisterLearnerRow[]>([]);
  readonly dirty = signal(false);
  readonly saving = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);
  readonly warnSaveText = signal('');
  readonly marks: ('P' | 'A' | 'L' | 'E')[] = ['P', 'A', 'L', 'E'];

  private pendingAction: (() => Promise<void>) | null = null;

  async ngOnInit(): Promise<void> {
    const qDate = this.route.snapshot.queryParamMap.get('date');
    const qClass = Number(this.route.snapshot.queryParamMap.get('classId'));
    this.date.set(qDate || this.state.clock()?.today || new Date().toISOString().slice(0, 10));
    if (qClass) this.classId.set(qClass);
    await this.loadAll();
  }

  private async loadAll(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      const sl = await this.api.attendanceClassStatusForDate(this.date());
      this.statusList.set(sl);
      const cid =
        this.classId() && sl.classes.some((c) => c.class_id === this.classId())
          ? this.classId()
          : sl.classes[0]?.class_id ?? null;
      this.classId.set(cid);
      if (cid) {
        const r = await this.api.registerLoad(cid, this.date());
        this.reg.set(r);
        this.rows.set(r.rows.map((row) => ({ ...row })));
        this.dirty.set(false);
      } else {
        this.reg.set(null);
        this.rows.set([]);
      }
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  private guard(action: () => Promise<void>): void {
    if (this.dirty()) {
      this.pendingAction = action;
      this.unsavedDialog?.nativeElement.showModal();
    } else {
      void action();
    }
  }

  async confirmDiscard(): Promise<void> {
    this.unsavedDialog?.nativeElement.close();
    this.dirty.set(false);
    if (this.pendingAction) {
      const fn = this.pendingAction;
      this.pendingAction = null;
      await fn();
    }
  }

  requestChangeClass(cid: number): void {
    this.guard(async () => {
      this.classId.set(cid);
      await this.loadAll();
    });
  }

  requestChangeDate(newDate: string): void {
    if (!newDate) return;
    this.guard(async () => {
      this.date.set(newDate);
      await this.loadAll();
    });
  }

  requestToday(): void {
    const t = this.state.clock()?.today || new Date().toISOString().slice(0, 10);
    this.requestChangeDate(t);
  }

  requestStepDay(dir: -1 | 1): void {
    this.guard(async () => {
      const next = await this.api.attendanceStepSchoolDay(this.date(), dir);
      this.date.set(next);
      await this.loadAll();
    });
  }

  setMark(learnerId: number, mark: 'P' | 'A' | 'L' | 'E'): void {
    this.rows.update((list) =>
      list.map((r) => (r.learner_id === learnerId ? { ...r, mark } : r))
    );
    this.dirty.set(true);
    this.notice.set(null);
  }

  setNote(learnerId: number, note: string): void {
    this.rows.update((list) =>
      list.map((r) => (r.learner_id === learnerId ? { ...r, note } : r))
    );
    this.dirty.set(true);
  }

  onSaveClick(): void {
    const r = this.reg();
    if (!r) return;
    if (r.is_future) {
      this.warnSaveText.set(`This register is for ${r.date}, which is after today. Save it anyway?`);
      this.warnSaveDialog?.nativeElement.showModal();
      return;
    }
    if (r.holiday_name) {
      this.warnSaveText.set(`${r.date} is a holiday (${r.holiday_name}). Save this register anyway?`);
      this.warnSaveDialog?.nativeElement.showModal();
      return;
    }
    void this.doSave();
  }

  async doSave(): Promise<void> {
    this.warnSaveDialog?.nativeElement.close();
    const r = this.reg();
    if (!r) return;
    this.saving.set(true);
    this.error.set(null);
    this.notice.set(null);
    try {
      const saved = await this.api.registerSave({
        class_id: r.class_id,
        date: r.date,
        marks: this.rows().map((row) => ({
          learner_id: row.learner_id,
          mark: row.mark,
          note: row.note,
        })),
      });
      this.reg.set(saved);
      this.rows.set(saved.rows.map((row) => ({ ...row })));
      this.dirty.set(false);
      this.statusList.set(await this.api.attendanceClassStatusForDate(r.date));
      await this.state.refreshShell();
      this.notice.set('Register saved.');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.saving.set(false);
    }
  }
}
