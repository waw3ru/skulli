import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {ApiService} from '../../core/services/api.service';
import {ClassDto, GradeDto, TeacherDto, UpsertClassRequest, UpsertResponse} from '../../core/models';

@Component({
  selector: 'app-classes',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Classes</h1>
        <button class="btn" (click)="editClass()">+ Add class</button>
      </div>

      <div class="card">
        <div class="field" style="width:220px; display:inline-block; margin-right:14px;">
          <label>Grade</label>
          <select [(ngModel)]="gradeFilter">
            <option value="">All grades</option>
            <option *ngFor="let g of grades" [value]="g.id">{{ g.name }}</option>
          </select>
        </div>
        <div class="field" style="width:220px; display:inline-block;">
          <label>Teacher</label>
          <select [(ngModel)]="teacherFilter">
            <option value="">All teachers</option>
            <option *ngFor="let t of teachers" [value]="t.id">{{ t.name }}</option>
          </select>
        </div>
      </div>

      <table class="table">
        <thead>
          <tr><th>Label</th><th>Grade</th><th>Stream</th><th>Teacher</th><th>Room</th><th></th></tr>
        </thead>
        <tbody>
          <tr *ngFor="let c of filtered">
            <td>{{ c.label }}</td><td>{{ c.grade_name }}</td><td>{{ c.stream || '—' }}</td>
            <td>{{ c.teacher_name || '—' }}</td><td>{{ c.room || '—' }}</td>
            <td><button class="btn small" (click)="editClass(c.id)">Edit</button></td>
          </tr>
        </tbody>
      </table>
      <div class="empty" *ngIf="filtered.length === 0 && classes.length > 0">No classes match filters.</div>
      <div class="empty" *ngIf="classes.length === 0">No classes yet.</div>
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { display: flex; align-items: center; gap: 14px; margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    select, input { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .empty { color: #6b5b63; margin-top: 16px; }
    .btn { padding: 6px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn:hover { filter: brightness(0.95); }
  `],
})
export class ClassesComponent implements OnInit {
  classes: ClassDto[] = [];
  filtered: ClassDto[] = [];
  grades: GradeDto[] = [];
  teachers: TeacherDto[] = [];
  gradeFilter = '';
  teacherFilter = '';

  constructor(private api: ApiService) {}

  async ngOnInit() {
    [this.classes, this.grades, this.teachers] = await Promise.all([
      this.api.listClasses(), this.api.listGrades(), this.api.listTeachers(),
    ]);
    this.filter();
  }

  filter() {
    this.filtered = this.classes.filter(c =>
      (this.gradeFilter ? c.grade_id === +this.gradeFilter : true) &&
      (this.teacherFilter ? c.teacher_id === +this.teacherFilter : true)
    );
  }

  async editClass(id?: number) {
    const c = id ? this.classes.find(x => x.id === id) : null;
    const label = prompt('Class label (e.g. 1A)', c ? c.label : '');
    if (label === null) return;
    const stream = prompt('Stream (A/B...)', c ? c.stream : '');
    if (stream === null) return;
    const room = prompt('Room', c ? (c.room || '') : '');
    if (room === null) return;
    const gradeName = prompt('Grade name', c ? c.grade_name : 'Grade 1');
    if (gradeName === null) return;
    const gradeId = this.grades.find(g => g.name === gradeName)?.id || this.grades[0]?.id || 0;
    const teacherName = prompt('Teacher name', c ? (c.teacher_name || '') : '');
    if (teacherName === null) return;
    const teacherId = this.teachers.find(t => t.name === teacherName)?.id || null;
    const req: UpsertClassRequest = {
      id: c ? c.id : undefined, label, stream, grade_id: gradeId, teacher_id: teacherId,
      room: room || null, notes: null,
    };
    const res: UpsertResponse = await this.api.upsertClass(req);
    if (res.ok) { this.ngOnInit(); } else { alert(res.error ?? 'Failed'); }
  }
}
