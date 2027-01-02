import { Component, ElementRef, ViewChild, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { AppStateService } from '../../core/app-state.service';
import { TauriApiService, extractError } from '../../core/tauri-api.service';
import { ImportPreview, ImportReport } from '../../core/models';

@Component({
  selector: 'app-import',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div>
        <h1>Import Workbook & Demo Data</h1>
        <p class="subtitle">
          Import <code>School_Management.xlsm</code> in a single transaction, or manage fictional Demo Mode data.
        </p>
      </div>

      @if (error()) {
        <div class="banner banner-error" role="alert">{{ error() }}</div>
      }
      @if (notice()) {
        <div class="banner banner-success" role="status">{{ notice() }}</div>
      }

      <section class="card stack">
        <h2>1. Select Excel Workbook (.xlsm)</h2>
        <div class="inline-row">
          <button type="button" class="btn btn-primary" (click)="chooseWorkbook()" [disabled]="busy()">
            Choose .xlsm Workbook…
          </button>
          <span class="path-text">{{ selectedPath() || 'No file selected' }}</span>
        </div>

        <div class="inline-row">
          <button type="button" class="btn btn-secondary" (click)="choosePicturesFolder()" [disabled]="busy()">
            Pictures Folder (optional)…
          </button>
          <span class="path-text">{{ picturesFolder() || 'Use workbook default ("Pictures")' }}</span>
        </div>

        <label class="checkbox-inline">
          <input type="checkbox" [(ngModel)]="asDemoMode" />
          Import as Demo Mode (shows SAMPLE DATA badge and fixes clock to 2026-11-04)
        </label>
      </section>

      @if (preview(); as p) {
        <section class="card stack">
          <div class="section-head">
            <h2>2. Preview — {{ p.school_name }}</h2>
            <span class="badge badge-plum">{{ p.current_term }}</span>
          </div>

          @for (w of p.warnings; track w) {
            <div class="banner banner-warn">{{ w }}</div>
          }

          <div class="kpi-grid">
            <div class="kpi"><span>Learners</span><strong>{{ p.learners }}</strong></div>
            <div class="kpi"><span>Classes</span><strong>{{ p.classes }}</strong></div>
            <div class="kpi"><span>Teachers</span><strong>{{ p.teachers }}</strong></div>
            <div class="kpi"><span>Registers</span><strong>{{ p.registers }}</strong></div>
            <div class="kpi"><span>Attendance Marks</span><strong>{{ p.attendance_marks }}</strong></div>
            <div class="kpi"><span>Assessments</span><strong>{{ p.assessments }}</strong></div>
            <div class="kpi"><span>Marks</span><strong>{{ p.marks }}</strong></div>
            <div class="kpi"><span>Payments</span><strong>{{ p.payments }}</strong></div>
            <div class="kpi"><span>Payment Plans</span><strong>{{ p.payment_plans }}</strong></div>
            <div class="kpi"><span>Terms / Holidays / Key Dates</span><strong>{{ p.terms }} / {{ p.holidays }} / {{ p.key_dates }}</strong></div>
          </div>

          <div class="actions">
            <button type="button" class="btn btn-copper" (click)="runImport()" [disabled]="busy()">
              {{ busy() ? 'Importing…' : 'Import Into Skulli' }}
            </button>
          </div>
        </section>
      }

      @if (report(); as r) {
        <section class="card stack">
          <h2>Import Complete — Academic Year {{ r.academic_year }}</h2>
          <p>
            Imported <strong>{{ r.learners }}</strong> learners,
            <strong>{{ r.classes }}</strong> classes,
            <strong>{{ r.teachers }}</strong> teachers,
            <strong>{{ r.registers }}</strong> registers,
            <strong>{{ r.attendance_marks }}</strong> attendance marks,
            <strong>{{ r.assessments }}</strong> assessments,
            <strong>{{ r.marks }}</strong> marks,
            <strong>{{ r.payments }}</strong> payments, and
            <strong>{{ r.payment_plans }}</strong> payment plans.
          </p>
          @if (r.rejected_rows.length) {
            <div class="banner banner-warn">
              {{ r.rejected_rows.length }} row(s) were rejected during import.
            </div>
            <div class="table-wrapper" tabindex="0" role="region" aria-label="Rejected import rows">
              <table class="data-table">
                <thead>
                  <tr><th>Sheet</th><th>Row</th><th>Reason</th></tr>
                </thead>
                <tbody>
                  @for (row of r.rejected_rows; track row.sheet + '-' + row.row_number) {
                    <tr>
                      <th>{{ row.sheet }}</th>
                      <td>{{ row.row_number }}</td>
                      <td>{{ row.reason }}</td>
                    </tr>
                  }
                </tbody>
              </table>
            </div>
          } @else {
            <div class="banner banner-success">0 rejected rows. All records linked by ID inside one transaction.</div>
          }
        </section>
      }

      @if (state.sidebar()?.demo_mode) {
        <section class="card danger-zone">
          <div>
            <h2>Clear Sample Data</h2>
            <p class="subtitle">
              Deletes all learners, classes, teachers, registers, marks, comments, payments, and payment plans.
              Admin lists, settings, templates, and user accounts are kept.
            </p>
          </div>
          <button type="button" class="btn btn-danger" (click)="openClearDialog()" [disabled]="busy()">
            Clear Sample Data…
          </button>
        </section>
      }

      <dialog #clearDialog aria-labelledby="clear-title">
        <div class="dialog-body">
          <h1 id="clear-title">Clear all sample data?</h1>
          <p>
            This removes every sample learner, class, teacher, register, mark, comment, payment, and payment plan,
            and turns Demo Mode off. Your Admin lists, settings, templates, and user accounts stay intact.
          </p>
          <form method="dialog" class="dialog-actions" (submit)="$event.preventDefault()">
            <button type="button" class="btn btn-secondary" autofocus (click)="clearDialog.close()">Cancel</button>
            <button type="button" class="btn btn-danger" (click)="confirmClear()">Clear Sample Data</button>
          </form>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page {
      display: flex;
      flex-direction: column;
      gap: 1rem;
    }

    h1 {
      margin: 0;
      font-size: 1.4rem;
      color: var(--plum-900);
    }

    h2 {
      margin: 0;
      font-size: 1.05rem;
      color: var(--plum-900);
    }

    .subtitle {
      margin: 0.15rem 0 0;
      color: var(--ink-500);
      font-size: 0.88rem;
    }

    .stack {
      display: flex;
      flex-direction: column;
      gap: 0.85rem;
    }

    .inline-row {
      display: flex;
      align-items: center;
      gap: 0.75rem;
      flex-wrap: wrap;
    }

    .path-text {
      color: var(--ink-600);
      font-size: 0.85rem;
      word-break: break-all;
    }

    .checkbox-inline {
      display: inline-flex;
      align-items: center;
      gap: 0.5rem;
      font-weight: 600;
      cursor: pointer;
    }

    .section-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
    }

    .kpi-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
      gap: 0.65rem;
    }

    .kpi {
      background: var(--plum-50);
      border: 1px solid var(--border);
      border-radius: var(--radius-sm);
      padding: 0.6rem 0.75rem;
      display: flex;
      flex-direction: column;
    }

    .kpi span {
      font-size: 0.75rem;
      color: var(--ink-500);
      font-weight: 600;
    }

    .kpi strong {
      font-size: 1.15rem;
      color: var(--plum-900);
    }

    .actions {
      display: flex;
      justify-content: flex-end;
    }

    .danger-zone {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 1rem;
      border-color: #e9b9b3;
      background: #fff9f8;
    }

    .dialog-body {
      padding: 1.25rem 1.4rem;
      display: flex;
      flex-direction: column;
      gap: 0.85rem;
    }

    .dialog-body h1 {
      font-size: 1.15rem;
    }

    .dialog-body p {
      margin: 0;
      color: var(--ink-600);
    }

    .dialog-actions {
      display: flex;
      justify-content: flex-end;
      gap: 0.5rem;
      margin-top: 0.4rem;
    }
  `,
})
export class ImportComponent {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);

  @ViewChild('clearDialog') clearDialog?: ElementRef<HTMLDialogElement>;

  readonly selectedPath = signal<string | null>(null);
  readonly picturesFolder = signal<string | null>(null);
  readonly preview = signal<ImportPreview | null>(null);
  readonly report = signal<ImportReport | null>(null);
  readonly busy = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);
  asDemoMode = true;

  async chooseWorkbook(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    this.report.set(null);
    try {
      const path = await this.api.pickWorkbookFile();
      if (!path) return;
      this.selectedPath.set(path);
      this.busy.set(true);
      const prev = await this.api.importXlsmPreview(path);
      this.preview.set(prev);
      this.asDemoMode = prev.sample_mode;
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.busy.set(false);
    }
  }

  async choosePicturesFolder(): Promise<void> {
    const folder = await this.api.pickFolder('Select Learner Pictures Folder');
    if (folder) {
      this.picturesFolder.set(folder);
    }
  }

  async runImport(): Promise<void> {
    const path = this.selectedPath();
    if (!path) return;
    this.busy.set(true);
    this.error.set(null);
    this.notice.set(null);
    try {
      const rep = await this.api.importXlsmCommit(path, {
        as_demo_mode: this.asDemoMode,
        pictures_folder: this.picturesFolder(),
      });
      this.report.set(rep);
      await this.state.refreshShell();
      this.notice.set('Workbook imported successfully.');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.busy.set(false);
    }
  }

  openClearDialog(): void {
    this.clearDialog?.nativeElement.showModal();
  }

  async confirmClear(): Promise<void> {
    this.clearDialog?.nativeElement.close();
    this.busy.set(true);
    this.error.set(null);
    this.notice.set(null);
    try {
      await this.api.demoClearSampleData();
      this.report.set(null);
      await this.state.refreshShell();
      this.notice.set('Sample data cleared. Demo Mode is now off.');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.busy.set(false);
    }
  }
}
