import { Component, ElementRef, OnInit, ViewChild, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Router } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import { AdminLists, ClassListItem, SubjectAssignmentInput, TeacherDetail, TeacherListItem } from '../../core/models';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-teachers',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Teachers</h1>
          <p class="subtitle">{{ teachers().length }} teachers · manage contact details, homeroom classes, and specialist subjects.</p>
        </div>
        <div class="head-actions">
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportAs('csv')">Export CSV</button>
          <button type="button" class="btn btn-secondary btn-sm" (click)="exportAs('xlsx')">Export XLSX</button>
          @if (canEdit()) {
            <button type="button" class="btn btn-copper btn-sm" (click)="startNew()">+ Add Teacher</button>
          }
        </div>
      </div>

      @if (error()) { <div class="banner banner-error" role="alert">{{ error() }}</div> }
      @if (notice()) { <div class="banner banner-success" role="status">{{ notice() }}</div> }

      <div class="split-layout">
        <section class="card list-pane">
          <search>
            <input type="search" [(ngModel)]="search" (input)="loadList()" placeholder="Search teachers…" class="search-input" />
          </search>
          <div class="table-wrapper list-scroll" tabindex="0" role="region" aria-label="Teachers list">
            <table class="data-table">
              <thead><tr><th>Name</th><th>Subjects</th><th>Phone</th></tr></thead>
              <tbody>
                @for (t of teachers(); track t.id) {
                  <tr class="click-row" [class.selected]="selectedId() === t.id" (click)="selectTeacher(t.id)">
                    <th>{{ t.name }}</th>
                    <td>{{ t.subjects_text }}</td>
                    <td>{{ t.phone }}</td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
        </section>

        <section class="card">
          <h2>{{ isNew() ? 'New Teacher' : form.name }}</h2>
          <form class="form-grid" (ngSubmit)="save()">
            <div class="field span-2">
              <label for="t-name">Teacher Name *</label>
              <input id="t-name" name="name" [(ngModel)]="form.name" required [disabled]="!canEdit()" />
            </div>
            <div class="field">
              <label for="t-phone">Phone</label>
              <input id="t-phone" name="phone" [(ngModel)]="form.phone" [disabled]="!canEdit()" />
            </div>
            <div class="field">
              <label for="t-email">Email</label>
              <input id="t-email" name="email" type="email" [(ngModel)]="form.email" [disabled]="!canEdit()" />
            </div>
            <div class="field span-2">
              <label for="t-subj">Subjects Summary</label>
              <input id="t-subj" name="subjects_text" [(ngModel)]="form.subjects_text" [disabled]="!canEdit()" />
            </div>
            <div class="field span-2">
              <label for="t-notes">Notes</label>
              <textarea id="t-notes" name="notes" rows="2" [(ngModel)]="form.notes" [disabled]="!canEdit()"></textarea>
            </div>

            @if (canEdit()) {
              <div class="field span-2">
                <label>Specialist Subject Assignments</label>
                <div class="assign-add">
                  <select [(ngModel)]="newAssignClassId" name="ac">
                    @for (c of classes(); track c.id) { <option [ngValue]="c.id">{{ c.code }}</option> }
                  </select>
                  <select [(ngModel)]="newAssignSubjectId" name="as">
                    @for (s of lists()?.subjects || []; track s.id) { <option [ngValue]="s.id">{{ s.name }}</option> }
                  </select>
                  <button type="button" class="btn btn-secondary btn-sm" (click)="addAssignment()">Add</button>
                </div>
                <div class="chip-list">
                  @for (sa of assignments(); track sa.class_id + '-' + sa.subject_id) {
                    <span class="badge badge-plum">
                      {{ className(sa.class_id) }} · {{ subjectName(sa.subject_id) }}
                      <button type="button" class="chip-x" (click)="removeAssignment(sa)" aria-label="Remove assignment">×</button>
                    </span>
                  }
                </div>
              </div>
              <div class="actions span-2">
                @if (!isNew()) {
                  <button type="button" class="btn btn-secondary btn-sm" (click)="archiveDialog.showModal()">Archive</button>
                }
                <button type="submit" class="btn btn-primary btn-sm">Save Teacher</button>
              </div>
            }
          </form>
        </section>

        <section class="card">
          <h2>Classes Taught</h2>
          <h3>Homeroom</h3>
          <div class="table-wrapper" tabindex="0" role="region" aria-label="Homeroom classes">
            <table class="data-table">
              <thead><tr><th>Class</th><th>Grade</th><th>Room</th></tr></thead>
              <tbody>
                @if (!detail()?.homeroom_classes?.length) {
                  <tr><td colspan="3" class="empty-cell">No homeroom class assigned.</td></tr>
                } @else {
                  @for (c of detail()!.homeroom_classes; track c.id) {
                    <tr class="click-row" (click)="openClass(c.id)">
                      <th>{{ c.code }}</th>
                      <td>{{ c.grade_name }}</td>
                      <td>{{ c.room }}</td>
                    </tr>
                  }
                }
              </tbody>
            </table>
          </div>
          @if (detail()?.subject_assignments?.length) {
            <h3 class="mt">Specialist Subjects</h3>
            <div class="chip-list">
              @for (sa of detail()!.subject_assignments; track sa.class_id + '-' + sa.subject_id) {
                <span class="badge badge-copper">{{ sa.class_code }} · {{ sa.subject_name }}</span>
              }
            </div>
          }
        </section>
      </div>

      <dialog #archiveDialog aria-labelledby="t-arch-title">
        <div class="dialog-body">
          <h1 id="t-arch-title">Archive {{ form.name }}?</h1>
          <p>The teacher will be hidden from active lists while keeping historical register records.</p>
          <div class="dialog-actions">
            <button type="button" class="btn btn-secondary" autofocus (click)="archiveDialog.close()">Cancel</button>
            <button type="button" class="btn btn-danger" (click)="confirmArchive()">Archive Teacher</button>
          </div>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 0.85rem; }
    .page-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 1rem; }
    h1 { margin: 0; font-size: 1.35rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.65rem; font-size: 1.02rem; color: var(--plum-900); }
    h3 { margin: 0 0 0.4rem; font-size: 0.78rem; text-transform: uppercase; color: var(--ink-500); }
    .mt { margin-top: 0.9rem; }
    .subtitle { margin: 0.1rem 0 0; color: var(--ink-500); font-size: 0.85rem; }
    .head-actions { display: flex; gap: 0.45rem; }
    .split-layout { display: grid; grid-template-columns: 1.05fr 1fr 0.95fr; gap: 0.85rem; align-items: start; }
    .list-pane { display: flex; flex-direction: column; gap: 0.6rem; }
    .search-input { width: 100%; min-height: 34px; padding: 0.3rem 0.6rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); }
    .list-scroll { max-height: 66vh; }
    .click-row { cursor: pointer; }
    .click-row.selected { background: var(--plum-100); }
    .empty-cell { text-align: center; color: var(--ink-500); padding: 1.2rem; }
    .form-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 0.65rem; }
    .span-2 { grid-column: 1 / -1; }
    .assign-add { display: grid; grid-template-columns: 1fr 1fr auto; gap: 0.4rem; margin-bottom: 0.4rem; }
    .assign-add select { min-height: 32px; padding: 0.25rem; border: 1px solid #8f809b; border-radius: var(--radius-sm); }
    .chip-list { display: flex; flex-wrap: wrap; gap: 0.35rem; }
    .chip-x { background: transparent; border: 0; color: inherit; cursor: pointer; font-weight: 800; padding: 0 0.2rem; }
    .actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
    .dialog-body { padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
    .dialog-body h1 { font-size: 1.1rem; }
    .dialog-body p { margin: 0; color: var(--ink-600); }
    .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
  `,
})
export class TeachersComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);
  private readonly router = inject(Router);

  @ViewChild('archiveDialog') archiveDialog?: ElementRef<HTMLDialogElement>;

  readonly teachers = signal<TeacherListItem[]>([]);
  readonly classes = signal<ClassListItem[]>([]);
  readonly lists = signal<AdminLists | null>(null);
  readonly detail = signal<TeacherDetail | null>(null);
  readonly selectedId = signal<number | null>(null);
  readonly isNew = signal(false);
  readonly assignments = signal<SubjectAssignmentInput[]>([]);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);
  search = '';
  newAssignClassId = 0;
  newAssignSubjectId = 0;
  form = { name: '', phone: '', email: '', subjects_text: '', notes: '' };

  readonly canEdit = computed(() => {
    const r = this.state.user()?.role;
    return r === 'admin' || r === 'office';
  });

  async ngOnInit(): Promise<void> {
    try {
      const [classes, lists] = await Promise.all([this.api.classesList(), this.api.adminListsGet()]);
      this.classes.set(classes);
      this.lists.set(lists);
      this.newAssignClassId = classes[0]?.id || 0;
      this.newAssignSubjectId = lists.subjects[0]?.id || 0;
      await this.loadList();
      if (this.teachers().length) await this.selectTeacher(this.teachers()[0].id);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadList(): Promise<void> {
    this.teachers.set(await this.api.teachersList(this.search || undefined));
  }

  async selectTeacher(id: number): Promise<void> {
    this.isNew.set(false);
    this.selectedId.set(id);
    this.error.set(null);
    this.notice.set(null);
    try {
      const d = await this.api.teacherGetDetail(id);
      this.detail.set(d);
      this.form = {
        name: d.teacher.name,
        phone: d.teacher.phone,
        email: d.teacher.email,
        subjects_text: d.teacher.subjects_text,
        notes: d.teacher.notes,
      };
      this.assignments.set(d.subject_assignments.map((s) => ({ class_id: s.class_id, subject_id: s.subject_id })));
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  startNew(): void {
    this.isNew.set(true);
    this.selectedId.set(null);
    this.detail.set(null);
    this.assignments.set([]);
    this.form = { name: '', phone: '', email: '', subjects_text: '', notes: '' };
  }

  addAssignment(): void {
    if (!this.newAssignClassId || !this.newAssignSubjectId) return;
    if (this.assignments().some((a) => a.class_id === this.newAssignClassId && a.subject_id === this.newAssignSubjectId)) return;
    this.assignments.set([...this.assignments(), { class_id: this.newAssignClassId, subject_id: this.newAssignSubjectId }]);
  }

  removeAssignment(sa: SubjectAssignmentInput): void {
    this.assignments.set(this.assignments().filter((a) => !(a.class_id === sa.class_id && a.subject_id === sa.subject_id)));
  }

  className(id: number): string {
    return this.classes().find((c) => c.id === id)?.code || String(id);
  }

  subjectName(id: number): string {
    return this.lists()?.subjects.find((s) => s.id === id)?.name || String(id);
  }

  async save(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      const id = await this.api.teacherSave({
        id: this.isNew() ? null : this.selectedId(),
        ...this.form,
        subject_assignments: this.assignments(),
      });
      await this.loadList();
      await this.selectTeacher(id);
      await this.state.refreshShell();
      this.notice.set('Teacher saved.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async confirmArchive(): Promise<void> {
    const id = this.selectedId();
    if (!id) return;
    this.archiveDialog?.nativeElement.close();
    try {
      await this.api.teacherArchive(id);
      await this.loadList();
      await this.state.refreshShell();
      this.notice.set('Teacher archived.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  openClass(classId: number): void {
    void this.router.navigate(['/classes'], { queryParams: { id: classId } });
  }

  async exportAs(format: 'csv' | 'xlsx'): Promise<void> {
    const dest = await this.api.saveExportFile('skulli-teachers', format);
    if (!dest) return;
    try {
      const count = await this.api.exportList('teachers', format, dest, this.search || undefined);
      this.notice.set(`Exported ${count} teachers to ${dest}.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }
}
