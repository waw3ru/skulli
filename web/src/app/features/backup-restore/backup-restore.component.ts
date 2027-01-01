import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgIf} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {BackupResponse, RestoreResponse} from '../../core/models';

@Component({
  selector: 'app-backup-restore',
  standalone: true,
  imports: [FormsModule, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Backup &amp; Restore</h1>
      </div>

      <div class="card">
        <h2>Automatic daily backup</h2>
        <p class="sub">Skulli automatically backs up the database once a day to the data folder.</p>
        <div class="actions">
          <button class="btn" (click)="doBackup()">Backup now</button>
        </div>
        <div class="ok" *ngIf="backupOk">{{ backupOk }}</div>
        <div class="error" *ngIf="backupErr">{{ backupErr }}</div>
      </div>

      <div class="card" style="margin-top:14px;">
        <h2>Restore from backup</h2>
        <p class="sub">Restore replaces the current database. Requires Admin. App must restart to take effect.</p>
        <div class="field">
          <label>Backup file path</label>
          <input [(ngModel)]="backupPath" placeholder="/path/to/skulli_backup_20261104.db" />
        </div>
        <div class="actions" style="margin-top:8px;">
          <button class="btn" (click)="doRestore()">Restore</button>
        </div>
        <div class="ok" *ngIf="restoreOk">{{ restoreOk }}</div>
        <div class="error" *ngIf="restoreErr">{{ restoreErr }}</div>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    h2 { font-size: 1.1rem; margin: 0 0 8px 0; color: #6b2a4a; border-bottom: 2px solid #e07a5f; padding-bottom: 4px; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .sub { color: #6b5b63; margin-bottom: 10px; font-size: 0.9rem; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    input { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; width: 100%; box-sizing: border-box; }
    .actions { display: flex; gap: 8px; }
    .btn { padding: 8px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn:hover { filter: brightness(0.95); }
    .ok { color: #1e7a34; margin-top: 8px; font-size: 0.85rem; }
    .error { color: #b00020; margin-top: 8px; font-size: 0.85rem; }
  `],
})
export class BackupRestoreComponent implements OnInit {
  backupPath = '';
  backupOk = '';
  backupErr = '';
  restoreOk = '';
  restoreErr = '';

  constructor(private api: ApiService) {}

  async ngOnInit() {}

  async doBackup() {
    this.backupOk = '';
    this.backupErr = '';
    try {
      const res: BackupResponse = await this.api.backup();
      if (res.ok) {
        this.backupOk = 'Backed up to ' + res.path;
      } else {
        this.backupErr = res.error ?? 'Backup failed';
      }
    } catch (e: any) {
      this.backupErr = e?.message ?? 'Backup failed';
    }
  }

  async doRestore() {
    this.restoreOk = '';
    this.restoreErr = '';
    if (!this.backupPath) {
      this.restoreErr = 'Enter a backup file path.';
      return;
    }
    try {
      const res: RestoreResponse = await this.api.restore({ backup_path: this.backupPath });
      if (res.ok) {
        this.restoreOk = 'Restored. Please restart the app.';
      } else {
        this.restoreErr = res.error ?? 'Restore failed';
      }
    } catch (e: any) {
      this.restoreErr = e?.message ?? 'Restore failed';
    }
  }
}
