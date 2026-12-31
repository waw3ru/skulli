import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {ApiService} from '../../core/services/api.service';
import {ImportResponse} from '../../core/models';
import {AuthService} from '../../core/services/auth.service';

@Component({
  selector: 'app-import',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="import">
      <h1>Import Workbook</h1>
      <p class="sub">Import sample data from the Excel/VBA workbook (.xlsm) into Skulli.</p>

      <div class="card">
        <div class="field">
          <label>Workbook path</label>
          <input [(ngModel)]="workbookPath" placeholder="/path/to/School_Management.xlsm" />
        </div>
        <div class="field">
          <label>Pictures folder (external)</label>
          <input [(ngModel)]="picturesDir" placeholder="/path/to/Pictures" />
          <p class="hint">Learner photos are stored here; only the path is recorded.</p>
        </div>
        <div class="actions">
          <button class="btn" (click)="import()" [disabled]="loading">Import</button>
          @if (demo) {
            <button class="btn ghost" (click)="clearSample()">Clear sample data</button>
          }
        </div>
        @if (demo) {
          <p class="sample-badge">SAMPLE DATA — fictional data, marked with a visible badge</p>
        }
      </div>

      @if (result) {
        <div class="result">
          <h2>Import result</h2>
          <table>
            <thead><tr><th>Table</th><th>Imported</th><th>Rejected</th></tr></thead>
            <tbody>
              @for (c of result.counts; track c.table) {
                <tr>
                  <td>{{ c.table }}</td><td>{{ c.imported }}</td><td class="rej">{{ c.rejected }}</td>
                </tr>
              }
            </tbody>
          </table>

          <h3>Rejected rows ({{ result.rejected.length }})</h3>
          @if (result.rejected.length) {
            <table>
              <thead><tr><th>Table</th><th>Row</th><th>Reason</th></tr></thead>
              <tbody>
                @for (r of result.rejected; track r.table + r.row) {
                  <tr>
                    <td>{{ r.table }}</td><td>{{ r.row }}</td><td>{{ r.reason }}</td>
                  </tr>
                }
              </tbody>
            </table>
          }
          @if (result.error && !result.ok) { <p class="error">{{ result.error }}</p> }
          @if (result.ok && !result.error) { <p class="ok">Import completed successfully.</p> }
        </div>
      }

      @if (err && !result) { <p class="error">{{ err }}</p> }
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    h1 { font-size: 1.6rem; margin: 0 0 4px 0; color: #6b2a4a; }
    .sub { color: #6b5b63; margin-bottom: 24px; font-size: 0.9rem; }
    .card { background: #fff; padding: 20px; border-radius: 10px; margin-bottom: 20px; border: 1px solid #e8dede; }
    .field { margin-bottom: 14px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    input { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; width: 100%; box-sizing: border-box; }
    .actions { display: flex; gap: 10px; }
    .btn { padding: 8px 16px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; }
    .btn:disabled { opacity: 0.6; }
    .btn.ghost { background: transparent; border: 1px solid #6b5b63; color: #6b5b63; }
    .sample-badge { display: inline-block; background: #e07a5f; color: #fff; padding: 4px 10px; border-radius: 10px; font-size: 0.85rem; font-weight: 700; margin-top: 8px; }
    .result { background: #fff; padding: 20px; border-radius: 10px; border: 1px solid #e8dede; }
    table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 10px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .rej { color: #b00020; }
    .ok { color: #1e7a34; margin-top: 10px; }
    .error { color: #b00020; margin-top: 10px; }
  `],
})
export class ImportComponent implements OnInit {
  workbookPath = '';
  picturesDir = '';
  loading = false;
  result: ImportResponse | null = null;
  err = '';
  demo = false;

  constructor(private api: ApiService, public auth: AuthService) {}

  async ngOnInit() {
    try {
      const s = await this.api.listSettings();
      const d = s.settings.find((x: { key: string }) => x.key === 'demo_mode');
      this.demo = d?.value === 'Yes';
    } catch {}
  }

  async import() {
    this.loading = true;
    this.err = '';
    this.result = null;
    try {
      this.result = await this.api.importWorkbook(this.workbookPath, this.picturesDir);
    } catch (e: any) {
      this.err = e?.message ?? 'Import failed';
    } finally {
      this.loading = false;
    }
  }

  async clearSample() {
    this.err = 'Clear sample data will be wired in the settings phase.';
  }
}
