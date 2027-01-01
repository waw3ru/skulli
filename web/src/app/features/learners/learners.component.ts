import {Component, OnInit} from '@angular/core';
import {FormsModule} from '@angular/forms';
import {NgFor, NgIf} from '@angular/common';
import {Router} from '@angular/router';
import {ApiService} from '../../core/services/api.service';
import {LearnerDto, LearnerProfileDto, UpsertLearnerRequest, UpsertResponse} from '../../core/models';

@Component({
  selector: 'app-learners',
  standalone: true,
  imports: [FormsModule, NgFor, NgIf],
  template: `
    <div class="page">
      <div class="page-header">
        <h1>Learners</h1>
        <button class="btn" (click)="editLearner()">+ Add learner</button>
      </div>

      <div class="card">
        <div class="field" style="width:300px;">
          <label>Search</label>
          <input [(ngModel)]="search" placeholder="name / learner no / class" />
        </div>
      </div>

      <table class="table">
        <thead>
          <tr>
            <th>Learner No</th><th>Name</th><th>Class</th><th>Status</th><th>Enrolled</th><th></th>
          </tr>
        </thead>
        <tbody>
          <tr *ngFor="let l of filtered">
            <td>{{ l.learner_no }}</td>
            <td (click)="openProfile(l.id)">{{ l.first_name }} {{ l.last_name }}</td>
            <td>{{ lClass(l) }}</td>
            <td><span class="pill" [class.archived]="l.archived">{{ l.status }}</span></td>
            <td>{{ l.enrolment_date || '-' }}</td>
            <td><button class="btn small" (click)="editLearner(l.id)">Edit</button></td>
          </tr>
        </tbody>
      </table>

      <div class="empty" *ngIf="filtered.length === 0 && search">No learners match.</div>
      <div class="empty" *ngIf="filtered.length === 0 && !search && learners.length === 0">No learners yet.</div>

      @if (profile) {
        <div class="card profile">
          <h2>{{ profile.learner.first_name }} {{ profile.learner.last_name }}</h2>
          <div class="profile-grid">
            <div><b>Learner No:</b> {{ profile.learner.learner_no }}</div>
            <div><b>Class:</b> {{ profile.class?.label || '—' }}</div>
            <div><b>Status:</b> {{ profile.learner.status }}</div>
            <div><b>DOB:</b> {{ profile.learner.dob || '—' }}</div>
            <div><b>Gender:</b> {{ profile.learner.gender || '—' }}</div>
            <div><b>Enrolled:</b> {{ profile.learner.enrolment_date || '—' }}</div>
            <div><b>Medical:</b> {{ profile.learner.medical_note || '—' }}</div>
            <div><b>Photo:</b> {{ profile.learner.photo_path || '—' }}</div>
          </div>
          <h3>Guardians</h3>
          <table class="table" style="margin-top:8px;">
            <thead><tr><th>Name</th><th>Relationship</th><th>Phone</th><th>Email</th></tr></thead>
            <tbody>
              <tr *ngFor="let g of profile.guardians">
                <td>{{ g.name }}</td><td>{{ g.relationship || '—' }}</td><td>{{ g.phone || '—' }}</td><td>{{ g.email || '—' }}</td>
              </tr>
            </tbody>
          </table>
          <div style="margin-top:14px;">
            <button class="btn" (click)="editLearner(profile.learner.id)">Edit details</button>
            @if (!profile.learner.archived) {
              <button class="btn danger" (click)="archiveLearner(profile.learner.id)">Archive learner</button>
            }
            <button class="btn ghost" (click)="profile = null">Close</button>
          </div>
        </div>
      }
    </div>
  `,
  styles: [`
    :host { display: block; font-family: system-ui, Segoe UI, sans-serif; color: #2b1b2a; }
    .page-header { display: flex; align-items: center; gap: 14px; margin-bottom: 14px; }
    h1 { font-size: 1.6rem; margin: 0; color: #6b2a4a; }
    .card { background: #fff; padding: 16px; border-radius: 10px; border: 1px solid #e8dede; margin-bottom: 14px; }
    .field { margin-bottom: 10px; display: flex; flex-direction: column; gap: 6px; }
    label { font-size: 0.85rem; font-weight: 700; color: #6b5b63; }
    input { padding: 8px 10px; border: 1px solid #d8ced3; border-radius: 6px; font-size: 0.95rem; width: 100%; box-sizing: border-box; }
    .table { width: 100%; border-collapse: collapse; font-size: 0.9rem; margin-top: 8px; }
    th { text-align: left; color: #6b5b63; padding: 8px; border-bottom: 1px solid #e8dede; }
    td { padding: 8px; border-bottom: 1px solid #f0ebeC; }
    .pill { padding: 2px 10px; border-radius: 12px; font-size: 0.8rem; font-weight: 700; border: 1px solid #d8ced3; }
    .pill.archived { background: #e8dede; color: #6b5b63; }
    .empty { color: #6b5b63; margin-top: 16px; }
    .btn { padding: 6px 14px; background: #e07a5f; border: none; color: #fff; border-radius: 6px; font-weight: 700; cursor: pointer; font-size: 0.9rem; }
    .btn.small { padding: 4px 10px; font-size: 0.8rem; }
    .btn.ghost { background: transparent; border: 1px solid #6b5b63; color: #6b5b63; margin-left: 8px; }
    .btn.danger { background: #b00020; }
    .btn:hover { filter: brightness(0.95); }
    .profile { margin-top: 14px; }
    .profile h2 { margin-top: 0; color: #6b2a4a; }
    .profile-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 10px; margin: 10px 0; font-size: 0.9rem; }
  `],
})
export class LearnersComponent implements OnInit {
  learners: LearnerDto[] = [];
  filtered: LearnerDto[] = [];
  search = '';
  profile: LearnerProfileDto | null = null;

  constructor(private api: ApiService, private router: Router) {}

  async ngOnInit() {
    this.load();
  }

  async load() {
    this.learners = await this.api.listLearners();
    this.filter();
  }

  filter() {
    const s = this.search.toLowerCase();
    this.filtered = this.learners.filter(l =>
      l.first_name.toLowerCase().includes(s) ||
      l.last_name.toLowerCase().includes(s) ||
      l.learner_no.toLowerCase().includes(s)
    );
  }

  lClass(l: LearnerDto) { return '—'; }

  async openProfile(id: number) {
    this.profile = await this.api.getLearnerProfile(id);
  }

  async editLearner(id?: number) {
    // Minimal inline edit via prompt for now; full form in later phase
    const learner = id ? this.learners.find(l => l.id === id) : null;
    const first = prompt('First name', learner ? learner.first_name : '');
    if (first === null) return;
    const last = prompt('Last name', learner ? learner.last_name : '');
    if (last === null) return;
    const no = prompt('Learner no', learner ? learner.learner_no : '');
    if (no === null) return;
    const req: UpsertLearnerRequest = {
      id: learner ? learner.id : undefined,
      learner_no: no, first_name: first, last_name: last,
      dob: learner?.dob, gender: learner?.gender, status: learner?.status,
      enrolment_date: learner?.enrolment_date, class_id: undefined,
      address: learner?.address, medical_note: learner?.medical_note, notes: learner?.notes,
    };
    const res: UpsertResponse = await this.api.upsertLearner(req);
    if (res.ok) { this.load(); } else { alert(res.error ?? 'Failed'); }
  }

  async archiveLearner(id: number) {
    if (!confirm('Archive this learner?')) return;
    await this.api.archiveLearner(id);
    this.load();
    this.profile = null;
  }
}
