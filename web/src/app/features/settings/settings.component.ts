import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {ApiService} from '../../core/services/api.service';
import {ListSettingsResponse, SettingResponse} from '../../core/models';
import {AuthService} from '../../core/services/auth.service';

@Component({
  selector: 'app-settings',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="settings">
      <h1>Settings</h1>
      <p class="sub">Admin &bull; {{ auth.user()?.username }} ({{ auth.user()?.role }})</p>

      <div class="section">
        <h2>Clock &amp; Demo Mode</h2>
        <div class="field">
          <label>Today (ISO YYYY-MM-DD)</label>
          <input [(ngModel)]="today" placeholder="2026-11-04" />
          <button class="btn" (click)="setToday()">Set Today</button>
          <p class="hint">Sets the injectable clock used by all business calculations.</p>
        </div>
        <div class="field">
          <label>Demo mode</label>
          <select [(ngModel)]="demoMode">
            <option value="no">No</option>
            <option value="Yes">Yes (SAMPLE DATA)</option>
          </select>
          <button class="btn" (click)="setDemoMode()">Apply</button>
        </div>
      </div>

      <div class="section">
        <h2>School Details</h2>
        <div class="grid">
          @for (k of schoolKeys; track k) {
            <div class="field">
              <label>{{ k }}</label>
              <input [(ngModel)]="vals[k]" />
              <button class="btn small" (click)="save(k)">Save</button>
            </div>
          }
        </div>
      </div>

      <div class="section">
        <h2>Business Rules</h2>
        <div class="grid">
          @for (k of ruleKeys; track k) {
            <div class="field">
              <label>{{ k }}</label>
              <input [(ngModel)]="vals[k]" />
              <button class="btn small" (click)="save(k)">Save</button>
            </div>
          }
        </div>
      </div>

      <div class="section">
        <h2>All Settings</h2>
        <table>
          <thead><tr><th>Key</th><th>Value</th><th></th></tr></thead>
          <tbody>
            @for (s of settings; track s.key) {
              <tr>
                <td>{{ s.key }}</td>
                <td><input [(ngModel)]="s.value" /></td>
                <td><button class="btn small" (click)="saveKey(s.key, s.value)">Save</button></td>
              </tr>
            }
          </tbody>
        </table>
      </div>

      @if (message) { <p class="ok">{{ message }}</p> }
      @if (err) { <p class="error">{{ err }}</p> }
    </div>
  `,
  styles: [`
    :host { display: block; padding: 0; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    h1 { font-size: 1.6rem; margin: 0 0 4px 0; color: #6b2a4a; }
    .sub { color: #6b5b63; margin-bottom: 24px; font-size: 0.9rem; }
    .section { background: #fff; padding: 20px; border-radius: 10px; margin-bottom: 20px; border: 1px solid #e8dede; }
    h2 { font-size: 1.1rem; margin-top: 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 6px; }
    .field { margin-bottom: 14px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    input, select { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 16px; }
    table { width: 100%; border-collapse: collapse; font-size: 0.9rem; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .btn { padding: 6px 12px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.85rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn:hover { background: #c95f3c; }
    .ok { color: #1e7a34; margin-top: 10px; }
    .error { color: #b00020; margin-top: 10px; }
  `],
})
export class SettingsComponent implements OnInit {
  settings: SettingResponse[] = [];
  vals: Record<string, string> = {};
  today = '';
  demoMode = 'no';
  message = '';
  err = '';

  readonly schoolKeys = ['school_name','school_address','school_contact','currency_symbol','currency_decimals','principal','picture_folder'];
  readonly ruleKeys = ['use_fees','count_late_as_present','risk_attendance','risk_drop'];

  constructor(private api: ApiService, public auth: AuthService) {}

  async ngOnInit() {
    this.load();
  }

  async load() {
    try {
      const res: ListSettingsResponse = await this.api.listSettings();
      this.settings = res.settings;
      for (const s of res.settings) this.vals[s.key] = s.value;
      this.today = this.vals['app_today'] ?? '';
      this.demoMode = this.vals['demo_mode'] ?? 'no';
    } catch { this.err = 'Failed to load settings'; }
  }

  async setToday() {
    try {
      await this.api.setToday(this.today);
      this.message = 'Today set';
      this.err = '';
    } catch (e: any) { this.err = e?.message ?? 'Failed to set today'; }
  }

  async setDemoMode() {
    try {
      await this.api.setSetting('demo_mode', this.demoMode);
      this.message = 'Demo mode updated';
      this.err = '';
    } catch (e: any) { this.err = e?.message ?? 'Failed'; }
  }

  async save(key: string) {
    try {
      await this.api.setSetting(key, this.vals[key]);
      this.message = `${key} saved`;
      this.err = '';
    } catch (e: any) { this.err = e?.message ?? 'Failed'; }
  }

  async saveKey(key: string, value: string) {
    try {
      await this.api.setSetting(key, value);
      this.message = `${key} saved`;
      this.err = '';
    } catch (e: any) { this.err = e?.message ?? 'Failed'; }
  }
}
