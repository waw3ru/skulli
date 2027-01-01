import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {TeacherDto, UpsertResponse, UpsertTeacherRequest} from '../../core/models';

@Component({
  selector: 'app-teachers',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Teachers</h1>
        <button class="btn" (click)="editTeacher()">+ Add teacher</button>
      </div>

      <table class="table">
        <thead>
          <tr><th>Name</th><th>Phone</th><th>Email</th><th></th></tr>
        </thead>
        <tbody>
          <tr *ngFor="let t of teachers">
            <td>{{ t.name }}</td><td>{{ t.phone || '—' }}</td><td>{{ t.email || '—' }}</td>
            <td><button class="btn small" (click)="editTeacher(t.id)">Edit</button></td>
          </tr>
        </tbody>
      </table>
      <div class="empty" *ngIf="teachers.length === 0">No teachers yet.</div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { display: flex; align-items: center; gap: 14px; margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .empty { color: #6b5b63; margin-top: 16px; }
    .btn { padding: 6px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn:hover { filter: brightness(0.95); }
  `],
})
export class TeachersComponent implements OnInit {
  teachers: TeacherDto[] = [];

  constructor(private api: ApiService) {}

  async ngOnInit() {
    this.teachers = await this.api.listTeachers();
  }

  async editTeacher(id?: number) {
    const t = id ? this.teachers.find(x => x.id === id) : null;
    const name = prompt('Teacher name', t ? t.name : '');
    if (name === null) return;
    const phone = prompt('Phone', t ? (t.phone || '') : '');
    if (phone === null) return;
    const email = prompt('Email', t ? (t.email || '') : '');
    if (email === null) return;
    const req: UpsertTeacherRequest = { id: t ? t.id : undefined, name, phone: phone || null, email: email || null };
    const res: UpsertResponse = await this.api.upsertTeacher(req);
    if (res.ok) { this.ngOnInit(); } else { alert(res.error ?? 'Failed'); }
  }
}
