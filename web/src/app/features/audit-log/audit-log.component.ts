import {Component, OnInit} from '@angular/core';
import {NgFor, NgIf} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {AuditLogDto} from '../../core/models';

@Component({
  selector: 'app-audit-log',
  standalone: true,
  imports: [NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Audit Log</h1>
      </div>
      <div class="card">
        <table class="table">
          <thead>
            <tr><th>When</th><th>User</th><th>Table</th><th>Record</th><th>Action</th><th>Old</th><th>New</th></tr>
          </thead>
          <tbody>
            <tr *ngFor="let a of logs; trackBy: trackLog">
              <td>{{ a.changed_at }}</td><td>{{ a.changed_by || '—' }}</td>
              <td>{{ a.table_name }}</td><td>{{ a.record_id }}</td>
              <td>{{ a.action }}</td>
              <td class="val">{{ a.old_value || '—' }}</td>
              <td class="val">{{ a.new_value || '—' }}</td>
            </tr>
          </tbody>
        </table>
        <div class="empty" *ngIf="logs.length === 0">No audit entries.</div>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.85rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 2px solid #6b2a4a; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .val { max-width: 200px; white-space: pre-wrap; overflow: hidden; text-overflow: ellipsis; }
    .empty { color: #6b5b63; margin-top: 10px; }
  `],
})
export class AuditLogComponent implements OnInit {
  logs: AuditLogDto[] = [];

  constructor(private api: ApiService) {}

  async ngOnInit() {
    this.logs = await this.api.listAuditLog(500);
  }

  trackLog = (_: number, a: AuditLogDto) => a.id;
}
