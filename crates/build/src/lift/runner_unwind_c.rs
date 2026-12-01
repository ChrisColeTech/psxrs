//! What the runner says when a nonlocal transfer cannot go on (`translator`'s `c_unwind.rs`): why,
//! and everything needed to find it, in one line and one write. The thread then halts.

pub const UNWIND: &str = r#"void lx_host_return(Cpu*c,uint64_t slot,uint64_t back);
int lx_listed(uint64_t at);
void lx_lost(const Cpu*c,uint64_t slot,uint64_t back,uint64_t site,uint32_t cls){char text[512];DWORD wrote=0;
 const char*why=cls==8?"past the host code that called the guest":cls==9?"to or from another stack":cls==10?"to a place that cannot be entered":"for an unknown reason";
 int n=snprintf(text,sizeof text,"lift transfer stopped %s: thread=%llu class=%u rip=%llx rsp=%llx; left call=%llx slot=%llx return=%llx; stopped at call=%llx slot=%llx return=%llx\n",why,
  (unsigned long long)current_thread_id(),cls,(unsigned long long)c->rip,(unsigned long long)c->gpr[4],(unsigned long long)c->left_site,(unsigned long long)c->left_slot,
  (unsigned long long)c->left_back,(unsigned long long)site,(unsigned long long)slot,(unsigned long long)back);
 fflush(stderr);if(n>0)WriteFile(GetStdHandle(STD_ERROR_HANDLE),text,(DWORD)n,&wrote,0);}
"#;
