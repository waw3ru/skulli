import { Component, ElementRef, OnInit, ViewChild, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { AppStateService } from '../../core/app-state.service';
import { TauriApiService, extractError } from '../../core/tauri-api.service';
import {
  AuditLogEntry,
  BackupInfo,
  BackupVerifyInfo,
  CronJobDto,
  CronJobRunDto,
  YearEndPreview,
} from '../../core/models';

type OpsTab = 'cron' | 'backups' | 'audit' | 'yearend';

@Component({
  selector: 'app-operations',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Operations & Automation</h1>
          <p class="subtitle">Recurring cron jobs (EAT UTC+03:00), SQLite backups & restore, audit log, and end-of-year rollover.</p>
        </div>
      </div>

      @if (error()) {
        <div class="banner banner-error" role="alert">{{ error() }}</div>
      }
      @if (notice()) {
        <div class="banner banner-success" role="status">{{ notice() }}</div>
      }

      <div class="tabs" role="tablist">
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'cron'" [class.active]="tab() === 'cron'" (click)="tab.set('cron'); loadCron()">
          Cron Jobs
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'backups'" [class.active]="tab() === 'backups'" (click)="tab.set('backups'); loadBackups()">
          Backups & Restore
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'audit'" [class.active]="tab() === 'audit'" (click)="tab.set('audit'); loadAudit()">
          Audit Log
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'yearend'" [class.active]="tab() === 'yearend'" (click)="tab.set('yearend'); loadYearEnd()">
          Year-End Wizard
        </button>
      </div>

      @switch (tab()) {
        @case ('cron') {
          <div class="stack">
            <section class="card">
              <h2>Recurring Jobs (Africa/Nairobi · EAT UTC+03:00)</h2>
              <p class="hint">Format: <code>minute hour day-of-month month day-of-week</code> (0/7=Sun, 1=Mon … 5=Fri).</p>
              <div class="table-wrap" tabindex="0" role="region" aria-label="Recurring cron jobs">
                <table class="data-table">
                  <thead>
                    <tr>
                      <th>Job</th>
                      <th>Cron Expression</th>
                      <th>Channel</th>
                      <th>Enabled</th>
                      <th>Auto-Send</th>
                      <th>Next Run</th>
                      <th>Last Status</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (j of cronJobs(); track j.job_key) {
                      <tr>
                        <th>
                          <div>{{ j.label }}</div>
                          <div class="muted small">{{ j.description }}</div>
                        </th>
                        <td><input class="cron-input" [(ngModel)]="j.cron_expr" [attr.aria-label]="'Cron for ' + j.label" /></td>
                        <td>
                          <select [(ngModel)]="j.channel" [disabled]="j.job_key === 'daily_backup' || j.job_key === 'payment_plan_check' || j.job_key === 'outbox_retry'">
                            <option value="system">System</option>
                            <option value="email">Email</option>
                            <option value="whatsapp">WhatsApp</option>
                            <option value="sms">SMS</option>
                          </select>
                        </td>
                        <td><input type="checkbox" [(ngModel)]="j.enabled" /></td>
                        <td>
                          <input type="checkbox" [(ngModel)]="j.auto_dispatch" [disabled]="j.job_key === 'daily_backup' || j.job_key === 'payment_plan_check'" />
                        </td>
                        <td class="small">{{ j.next_run_eat || 'Disabled' }}</td>
                        <td>
                          @if (j.last_status) {
                            <span class="badge" [class.badge-green]="j.last_status === 'ok'" [class.badge-red]="j.last_status === 'failed'">
                              {{ j.last_status }}
                            </span>
                            <div class="muted small">{{ j.last_message }}</div>
                          } @else {
                            <span class="muted small">Never run</span>
                          }
                        </td>
                        <td class="nowrap">
                          <button type="button" class="btn btn-secondary btn-xs" (click)="saveCron(j)">Save</button>
                          <button type="button" class="btn btn-primary btn-xs" (click)="runCronNow(j)">Run Now</button>
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            </section>

            <section class="card">
              <h2>Recent Job Runs</h2>
              <div class="table-wrap short" tabindex="0" role="region" aria-label="Cron run history">
                <table class="data-table">
                  <thead><tr><th>Job</th><th>Finished</th><th>Status</th><th>Summary</th></tr></thead>
                  <tbody>
                    @for (r of cronRuns(); track r.id) {
                      <tr>
                        <th>{{ r.job_key }}</th>
                        <td class="small">{{ r.finished_at }}</td>
                        <td><span class="badge" [class.badge-green]="r.status === 'ok'" [class.badge-red]="r.status === 'failed'">{{ r.status }}</span></td>
                        <td>{{ r.summary }}</td>
                      </tr>
                    } @empty {
                      <tr><td colspan="4" class="muted">No cron runs recorded yet.</td></tr>
                    }
                  </tbody>
                </table>
              </div>
            </section>
          </div>
        }

        @case ('backups') {
          <div class="stack">
            <section class="card">
              <div class="card-head">
                <div>
                  <h2>Database Backups (WAL-safe VACUUM INTO)</h2>
                  <p class="subtitle">Automatic backups prune beyond the retention count. Restoring always creates a <code>pre-restore-*.db</code> safety copy.</p>
                </div>
                <button type="button" class="btn btn-primary btn-sm" (click)="createBackupNow()">Create Backup Now</button>
              </div>

              @if (verifyResult(); as v) {
                <div class="banner" [class.banner-success]="v.integrity_ok" [class.banner-error]="!v.integrity_ok">
                  {{ v.message }}
                </div>
              }

              <div class="table-wrap" tabindex="0" role="region" aria-label="Database backups">
                <table class="data-table">
                  <thead><tr><th>Backup File</th><th class="num">Size</th><th>Created</th><th></th></tr></thead>
                  <tbody>
                    @for (b of backups(); track b.path) {
                      <tr>
                        <th>{{ b.filename }}</th>
                        <td class="num">{{ formatBytes(b.size_bytes) }}</td>
                        <td class="small">{{ b.created_at }}</td>
                        <td class="num nowrap">
                          <button type="button" class="btn btn-secondary btn-xs" (click)="verifyBackup(b)">Verify</button>
                          <button type="button" class="btn btn-danger btn-xs" (click)="promptRestore(b)">Restore</button>
                        </td>
                      </tr>
                    } @empty {
                      <tr><td colspan="4" class="muted">No backups created yet. Click <strong>Create Backup Now</strong>.</td></tr>
                    }
                  </tbody>
                </table>
              </div>
            </section>
          </div>
        }

        @case ('audit') {
          <section class="card stack">
            <div class="card-head">
              <h2>Audit Log</h2>
              <div class="filter-row">
                <input type="search" placeholder="Search summary or user…" [(ngModel)]="auditSearch" (keyup.enter)="loadAudit()" />
                <input type="date" [(ngModel)]="auditFrom" aria-label="From date" />
                <input type="date" [(ngModel)]="auditTo" aria-label="To date" />
                <button type="button" class="btn btn-secondary btn-sm" (click)="loadAudit()">Filter</button>
                <button type="button" class="btn btn-secondary btn-sm" (click)="exportAudit('csv')">Export CSV</button>
                <button type="button" class="btn btn-secondary btn-sm" (click)="exportAudit('xlsx')">Export XLSX</button>
              </div>
            </div>
            <div class="table-wrap tall" tabindex="0" role="region" aria-label="Audit log">
              <table class="data-table">
                <thead><tr><th>Time</th><th>User</th><th>Action</th><th>Entity</th><th>Summary</th></tr></thead>
                <tbody>
                  @for (e of auditEntries(); track e.id) {
                    <tr>
                      <td class="small nowrap">{{ e.occurred_at.slice(0, 19).replace('T', ' ') }}</td>
                      <td>{{ e.username || 'system' }}</td>
                      <td><span class="badge badge-plum">{{ e.action }}</span></td>
                      <td class="small">{{ e.entity_type }} #{{ e.entity_id }}</td>
                      <td>{{ e.summary }}</td>
                    </tr>
                  } @empty {
                    <tr><td colspan="5" class="muted">No matching audit entries.</td></tr>
                  }
                </tbody>
              </table>
            </div>
          </section>
        }

        @case ('yearend') {
          @if (yearEnd(); as ye) {
            <div class="stack">
              <section class="card">
                <h2>End-of-Year Rollover Wizard ({{ ye.source_year_name }} → {{ yearForm.new_year_name }})</h2>
                <p class="subtitle">Closes the current academic year, copies fee structures, clones classes, and creates new enrolments without deleting any historical marks, attendance, or payments.</p>

                <div class="form-grid" style="margin-top: 0.85rem;">
                  <div class="field">
                    <label>New Academic Year Name</label>
                    <input [(ngModel)]="yearForm.new_year_name" />
                  </div>
                  <div class="field">
                    <label>Term 1 Name</label>
                    <input [(ngModel)]="yearForm.term1_name" />
                  </div>
                  <div class="field">
                    <label>Year Start</label>
                    <input type="date" [(ngModel)]="yearForm.new_start_date" />
                  </div>
                  <div class="field">
                    <label>Year End</label>
                    <input type="date" [(ngModel)]="yearForm.new_end_date" />
                  </div>
                  <div class="field">
                    <label>Term 1 Start</label>
                    <input type="date" [(ngModel)]="yearForm.term1_start" />
                  </div>
                  <div class="field">
                    <label>Term 1 End</label>
                    <input type="date" [(ngModel)]="yearForm.term1_end" />
                  </div>
                </div>

                <div class="card-head" style="margin-top: 0.9rem;">
                  <span class="muted">
                    {{ ye.learner_count }} learners · {{ ye.promote_count }} promote · {{ ye.graduate_count }} graduate
                  </span>
                  <button type="button" class="btn btn-primary btn-sm" (click)="openYearEndDialog()">Execute Rollover</button>
                </div>

                <div class="table-wrap" tabindex="0" role="region" aria-label="Year-end learner decisions">
                  <table class="data-table">
                    <thead><tr><th>Learner</th><th>Current Class</th><th>Action</th><th>Next Grade</th></tr></thead>
                    <tbody>
                      @for (l of ye.learners; track l.learner_id) {
                        <tr>
                          <th>{{ l.full_name }} <span class="muted small">({{ l.learner_no }})</span></th>
                          <td>{{ l.current_class_code }}</td>
                          <td>
                            <select [(ngModel)]="l.suggested_action">
                              <option value="promote">Promote</option>
                              <option value="retain">Retain</option>
                              <option value="graduate">Graduate</option>
                            </select>
                          </td>
                          <td>{{ l.suggested_action === 'promote' ? (l.target_grade_name || 'Graduate') : l.suggested_action === 'retain' ? l.current_grade_name : 'Graduated' }}</td>
                        </tr>
                      }
                    </tbody>
                  </table>
                </div>
              </section>
            </div>
          } @else {
            <div class="card">Loading year-end preview…</div>
          }
        }
      }

      <dialog #restoreDialog class="modal-dialog">
        <h3>Restore Database Backup</h3>
        <p>Restore <strong>{{ pendingRestore()?.filename }}</strong>? Skulli will save a <code>pre-restore-*.db</code> safety backup of the current database first.</p>
        <div class="dialog-actions">
          <button type="button" class="btn btn-secondary" (click)="restoreDialog.close()">Cancel</button>
          <button type="button" class="btn btn-danger" (click)="confirmRestore(restoreDialog)">Restore Backup</button>
        </div>
      </dialog>

      <dialog #yearEndDialog class="modal-dialog">
        <h3>Confirm Year-End Rollover</h3>
        <p>Close <strong>{{ yearEnd()?.source_year_name }}</strong> and start <strong>{{ yearForm.new_year_name }}</strong> for {{ yearEnd()?.learner_count }} learners? Past attendance, marks, and payments will remain preserved.</p>
        <div class="dialog-actions">
          <button type="button" class="btn btn-secondary" (click)="yearEndDialog.close()">Cancel</button>
          <button type="button" class="btn btn-primary" (click)="confirmYearEnd(yearEndDialog)">Run Rollover</button>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 1rem; }
    .page-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.4rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.45rem; font-size: 1rem; color: var(--plum-900); }
    .subtitle { margin: 0.15rem 0 0; color: var(--ink-500); font-size: 0.86rem; }
    .tabs { display: flex; gap: 0.35rem; border-bottom: 1px solid var(--border); padding-bottom: 0.45rem; flex-wrap: wrap; }
    .tabs button { background: transparent; border: 1px solid transparent; border-radius: var(--radius-sm); padding: 0.45rem 0.85rem; font-weight: 600; color: var(--ink-600); cursor: pointer; }
    .tabs button.active { background: var(--plum-800); color: #fff; }
    .stack { display: flex; flex-direction: column; gap: 1rem; }
    .card-head { display: flex; justify-content: space-between; align-items: center; gap: 0.6rem; flex-wrap: wrap; margin-bottom: 0.5rem; }
    .filter-row { display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; }
    .form-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.7rem; }
    .cron-input { width: 120px; font-family: monospace; font-size: 0.8rem; }
    .table-wrap { max-height: 440px; overflow: auto; }
    .table-wrap.short { max-height: 240px; }
    .table-wrap.tall { max-height: 520px; }
    .hint { font-size: 0.78rem; color: var(--ink-500); margin: 0 0 0.6rem; }
    .muted { color: var(--ink-500); font-weight: 400; }
    .small { font-size: 0.74rem; }
    .nowrap { white-space: nowrap; }
    .btn-xs { padding: 0.22rem 0.5rem; font-size: 0.74rem; margin-left: 0.2rem; }
    .btn-danger { background: #b42318; color: #fff; border: 1px solid #912018; }
    .modal-dialog { border: 1px solid var(--border); border-radius: var(--radius-md); padding: 1.15rem 1.25rem; max-width: 440px; width: 92vw; }
    .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 1rem; }
    @media (max-width: 960px) { .form-grid { grid-template-columns: 1fr; } }
  `,
})
export class OperationsComponent implements OnInit {
  private readonly api = inject(TauriApiService);
  private readonly state = inject(AppStateService);

  @ViewChild('restoreDialog') restoreDialog?: ElementRef<HTMLDialogElement>;
  @ViewChild('yearEndDialog') yearEndDialog?: ElementRef<HTMLDialogElement>;

  readonly tab = signal<OpsTab>('cron');
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);

  readonly cronJobs = signal<CronJobDto[]>([]);
  readonly cronRuns = signal<CronJobRunDto[]>([]);
  readonly backups = signal<BackupInfo[]>([]);
  readonly verifyResult = signal<BackupVerifyInfo | null>(null);
  readonly pendingRestore = signal<BackupInfo | null>(null);
  readonly auditEntries = signal<AuditLogEntry[]>([]);
  readonly yearEnd = signal<YearEndPreview | null>(null);

  auditSearch = '';
  auditFrom = '';
  auditTo = '';

  yearForm = {
    new_year_name: '',
    new_start_date: '',
    new_end_date: '',
    term1_name: 'Term 1',
    term1_start: '',
    term1_end: '',
  };

  async ngOnInit(): Promise<void> {
    await this.loadCron();
  }

  async loadCron(): Promise<void> {
    this.error.set(null);
    try {
      const [jobs, runs] = await Promise.all([
        this.api.cronJobsList(),
        this.api.cronRunsList(null, 50),
      ]);
      this.cronJobs.set(jobs);
      this.cronRuns.set(runs);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async saveCron(j: CronJobDto): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      await this.api.cronJobUpdate({
        job_key: j.job_key,
        cron_expr: j.cron_expr,
        enabled: j.enabled,
        channel: j.channel,
        auto_dispatch: j.auto_dispatch,
      });
      this.notice.set(`Saved schedule for ${j.label}.`);
      await this.loadCron();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async runCronNow(j: CronJobDto): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      const run = await this.api.cronJobRunNow(j.job_key);
      this.notice.set(`${j.label}: ${run.summary}`);
      await this.loadCron();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadBackups(): Promise<void> {
    this.error.set(null);
    try {
      this.backups.set(await this.api.backupsList());
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async createBackupNow(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      const info = await this.api.backupCreate(null);
      this.notice.set(`Created backup ${info.filename} (${this.formatBytes(info.size_bytes)}).`);
      await this.loadBackups();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async verifyBackup(b: BackupInfo): Promise<void> {
    this.error.set(null);
    try {
      this.verifyResult.set(await this.api.backupVerify(b.path));
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  promptRestore(b: BackupInfo): void {
    this.pendingRestore.set(b);
    this.restoreDialog?.nativeElement.showModal();
  }

  async confirmRestore(dialog: HTMLDialogElement): Promise<void> {
    const b = this.pendingRestore();
    if (!b) return;
    dialog.close();
    this.error.set(null);
    try {
      const res = await this.api.backupRestore(b.path);
      this.verifyResult.set(res);
      this.notice.set(`Restored ${b.filename}. ${res.message}`);
      await this.state.refreshShell();
      await this.loadBackups();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadAudit(): Promise<void> {
    this.error.set(null);
    try {
      this.auditEntries.set(
        await this.api.auditLogList({
          search: this.auditSearch || undefined,
          from_date: this.auditFrom || undefined,
          to_date: this.auditTo || undefined,
          limit: 300,
        })
      );
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async exportAudit(format: 'csv' | 'xlsx'): Promise<void> {
    const dest = await this.api.saveExportFile('Skulli Audit Log', format);
    if (!dest) return;
    try {
      const n = await this.api.exportAuditLog(
        {
          search: this.auditSearch || undefined,
          from_date: this.auditFrom || undefined,
          to_date: this.auditTo || undefined,
          limit: 2000,
        },
        format,
        dest
      );
      this.notice.set(`Exported ${n} audit rows to ${dest}`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadYearEnd(): Promise<void> {
    this.error.set(null);
    try {
      const preview = await this.api.yearendPreview(null);
      this.yearEnd.set(preview);
      this.yearForm.new_year_name = preview.suggested_new_year_name;
      this.yearForm.new_start_date = preview.suggested_start_date;
      this.yearForm.new_end_date = preview.suggested_end_date;
      this.yearForm.term1_start = `${preview.suggested_new_year_name}-01-12`;
      this.yearForm.term1_end = `${preview.suggested_new_year_name}-04-03`;
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  openYearEndDialog(): void {
    this.yearEndDialog?.nativeElement.showModal();
  }

  async confirmYearEnd(dialog: HTMLDialogElement): Promise<void> {
    const ye = this.yearEnd();
    if (!ye) return;
    dialog.close();
    this.error.set(null);
    try {
      const report = await this.api.yearendExecute({
        source_year_id: ye.source_year_id,
        new_year_name: this.yearForm.new_year_name,
        new_start_date: this.yearForm.new_start_date,
        new_end_date: this.yearForm.new_end_date,
        term1_name: this.yearForm.term1_name,
        term1_start: this.yearForm.term1_start,
        term1_end: this.yearForm.term1_end,
        decisions: ye.learners.map((l) => ({
          learner_id: l.learner_id,
          action: l.suggested_action,
        })),
      });
      this.notice.set(
        `Rolled over to ${report.new_year_name}: ${report.promoted} promoted, ${report.retained} retained, ${report.graduated} graduated.`
      );
      await this.state.refreshShell();
      await this.loadYearEnd();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }
}
