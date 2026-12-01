//! Runtime C for the crypto extensions (AES-NI/VAES, PCLMULQDQ/VPCLMULQDQ, SHA-NI), written
//! portably: no host intrinsic, so the generated C does not depend on the host CPU having the
//! extension (SHA-NI in particular is absent from many x86-64-v3 hosts) and stays usable for the
//! wasm lane. Semantics follow the Intel SDM operation sections of each instruction and
//! FIPS-197 / FIPS-180-4; `tests/crypto_lowerings.rs` checks the tables and the emitted calls,
//! and `tests/executed_crypto.rs` runs every helper against the host CPU's own instructions.

use std::fmt::Write;

/// The AES S-box: the multiplicative inverse in GF(2^8) mod x^8+x^4+x^3+x+1, then the affine
/// transform (FIPS-197 section 5.1.1).
pub fn sbox() -> [u8; 256] {
    let mut table = [0u8; 256];
    for (value, slot) in table.iter_mut().enumerate() {
        let inverse = inverse(value as u8);
        let mut out = inverse;
        for shift in 1..5 {
            out ^= inverse.rotate_left(shift);
        }
        *slot = out ^ 0x63;
    }
    table
}

fn multiply(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0;
    while b != 0 {
        if b & 1 != 0 {
            product ^= a;
        }
        a = (a << 1) ^ if a & 0x80 != 0 { 0x1b } else { 0 };
        b >>= 1;
    }
    product
}

/// x^254 = x^-1 in GF(2^8); 0 maps to 0.
fn inverse(value: u8) -> u8 {
    let mut result = 1;
    for _ in 0..254 {
        result = multiply(result, value);
    }
    if value == 0 { 0 } else { result }
}

fn table(name: &str, values: &[u8; 256]) -> String {
    let mut text = format!("static const uint8_t {name}[256]={{");
    for (index, value) in values.iter().enumerate() {
        if index % 20 == 0 {
            text.push('\n');
        }
        let _ = write!(text, "{value},");
    }
    text.push_str("};\n");
    text
}

/// The crypto helpers with their two S-box tables.
pub fn header() -> String {
    let forward = sbox();
    let mut backward = [0u8; 256];
    for (value, substituted) in forward.iter().enumerate() {
        backward[*substituted as usize] = value as u8;
    }
    format!(
        "{}{}{AES}{CARRYLESS}{SHA1}{SHA256}",
        table("LX_AES_SBOX", &forward),
        table("LX_AES_INV", &backward)
    )
}

/// One AES round on a 16-byte state laid out as the instruction sees it (byte 4*column+row).
/// Encrypt: ShiftRows, SubBytes, MixColumns (not in the last round), AddRoundKey; decrypt: the
/// inverse steps in the order AESDEC gives them. `lx_vec_aes` applies it to each 128-bit lane.
const AES: &str = r#"
static inline uint8_t lx_gf2(uint8_t x){return (uint8_t)((x<<1)^((x>>7)*0x1b));}
static inline uint8_t lx_gfm(uint8_t x,uint8_t y){uint8_t r=0;while(y){if(y&1)r^=x;x=lx_gf2(x);y>>=1;}return r;}
static inline void lx_aes_mix(uint8_t*t,int dec){for(int k=0;k<4;k++){uint8_t*q=t+k*4,a=q[0],b=q[1],e=q[2],f=q[3];
  if(dec){q[0]=lx_gfm(a,14)^lx_gfm(b,11)^lx_gfm(e,13)^lx_gfm(f,9);q[1]=lx_gfm(a,9)^lx_gfm(b,14)^lx_gfm(e,11)^lx_gfm(f,13);
    q[2]=lx_gfm(a,13)^lx_gfm(b,9)^lx_gfm(e,14)^lx_gfm(f,11);q[3]=lx_gfm(a,11)^lx_gfm(b,13)^lx_gfm(e,9)^lx_gfm(f,14);}
  else{q[0]=lx_gf2(a)^lx_gf2(b)^b^e^f;q[1]=a^lx_gf2(b)^lx_gf2(e)^e^f;q[2]=a^b^lx_gf2(e)^lx_gf2(f)^f;
    q[3]=lx_gf2(a)^a^b^e^lx_gf2(f);}}}
static inline void lx_aes_round(uint8_t*s,const uint8_t*key,int dec,int last){uint8_t t[16];
  for(int k=0;k<4;k++)for(int r=0;r<4;r++){int from=dec?((k-r)&3):((k+r)&3);
    t[k*4+r]=(dec?LX_AES_INV:LX_AES_SBOX)[s[from*4+r]];}
  if(!last)lx_aes_mix(t,dec);for(int i=0;i<16;i++)s[i]=t[i]^key[i];}
static inline void lx_vec_aes(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,int dec,int last,int zu){
  uint8_t a[32],b[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);
  for(uint32_t h=0;h<n;h+=16)lx_aes_round(a+h,b+h,dec,last);lx_vec_put(c,d,0,n,a);if(zu)lx_vec_zero_upper(c,d);}
/* AESIMC: InvMixColumns alone. */
static inline void lx_vec_aesimc(Cpu*c,int d,int sr,uint64_t sa,int zu){uint8_t a[16];lx_vec_get(c,sr,sa,16,a);
  lx_aes_mix(a,1);lx_vec_put(c,d,0,16,a);if(zu)lx_vec_zero_upper(c,d);}
/* AESKEYGENASSIST: SubWord of dwords 1 and 3, and each rotated right one byte with the round constant. */
static inline void lx_vec_aeskeygen(Cpu*c,int d,int sr,uint64_t sa,uint32_t rcon,int zu){uint8_t a[16],z[16];
  lx_vec_get(c,sr,sa,16,a);for(int h=0;h<2;h++){uint8_t w[4];for(int i=0;i<4;i++)w[i]=LX_AES_SBOX[a[h*8+4+i]];
    memcpy(z+h*8,w,4);z[h*8+4]=w[1]^(uint8_t)rcon;z[h*8+5]=w[2];z[h*8+6]=w[3];z[h*8+7]=w[0];}
  lx_vec_put(c,d,0,16,z);if(zu)lx_vec_zero_upper(c,d);}
"#;

/// PCLMULQDQ: the 128-bit carry-less product of one quadword of each source per 128-bit lane;
/// immediate bit 0 picks the first source's quadword, bit 4 the second's.
const CARRYLESS: &str = r#"
static inline void lx_vec_clmul(Cpu*c,int d,int ar,uint64_t aa,int br,uint64_t ba,uint32_t n,uint32_t imm,int zu){
  uint8_t a[32],b[32],z[32];lx_vec_get(c,ar,aa,n,a);lx_vec_get(c,br,ba,n,b);for(uint32_t h=0;h<n;h+=16){uint64_t x,y,lo=0,hi=0;
    memcpy(&x,a+h+(imm&1)*8,8);memcpy(&y,b+h+((imm>>4)&1)*8,8);
    for(int i=0;i<64;i++)if((y>>i)&1){lo^=x<<i;if(i)hi^=x>>(64-i);}
    memcpy(z+h,&lo,8);memcpy(z+h+8,&hi,8);}
  lx_vec_put(c,d,0,n,z);if(zu)lx_vec_zero_upper(c,d);}
"#;

/// SHA-1: words are the vector's dwords, word 3 (bits 127:96) the most significant.
const SHA1: &str = r#"
static inline uint32_t lx_rol32(uint32_t x,int n){return (x<<n)|(x>>(32-n));}
static inline void lx_vec_sha1rnds4(Cpu*c,int d,int sr,uint64_t sa,uint32_t imm){uint32_t s[4],w[4];
  static const uint32_t K[4]={0x5a827999u,0x6ed9eba1u,0x8f1bbcdcu,0xca62c1d6u};
  lx_vec_get(c,d,0,16,(uint8_t*)s);lx_vec_get(c,sr,sa,16,(uint8_t*)w);uint32_t A=s[3],B=s[2],C=s[1],D=s[0],E=0;
  for(int i=0;i<4;i++){uint32_t f=(imm&3)==0?(B&C)^(~B&D):(imm&3)==2?(B&C)^(B&D)^(C&D):B^C^D;
    uint32_t t=f+lx_rol32(A,5)+w[3-i]+E+K[imm&3];E=D;D=C;C=lx_rol32(B,30);B=A;A=t;}
  s[3]=A;s[2]=B;s[1]=C;s[0]=D;lx_vec_put(c,d,0,16,(const uint8_t*)s);}
static inline void lx_vec_sha1nexte(Cpu*c,int d,int sr,uint64_t sa){uint32_t s[4],w[4];
  lx_vec_get(c,d,0,16,(uint8_t*)s);lx_vec_get(c,sr,sa,16,(uint8_t*)w);w[3]+=lx_rol32(s[3],30);
  lx_vec_put(c,d,0,16,(const uint8_t*)w);}
static inline void lx_vec_sha1msg(Cpu*c,int d,int sr,uint64_t sa,int second){uint32_t s[4],w[4],z[4];
  lx_vec_get(c,d,0,16,(uint8_t*)s);lx_vec_get(c,sr,sa,16,(uint8_t*)w);
  if(second){z[3]=lx_rol32(s[3]^w[2],1);z[2]=lx_rol32(s[2]^w[1],1);z[1]=lx_rol32(s[1]^w[0],1);z[0]=lx_rol32(s[0]^z[3],1);}
  else{z[3]=s[1]^s[3];z[2]=s[0]^s[2];z[1]=w[3]^s[1];z[0]=w[2]^s[0];}
  lx_vec_put(c,d,0,16,(const uint8_t*)z);}
"#;

/// SHA-256: two rounds on (C,D,G,H) in the destination and (A,B,E,F) in the source with the
/// two message-plus-constant words in XMM0, and the two message-schedule halves.
const SHA256: &str = r#"
static inline uint32_t lx_ror32(uint32_t x,int n){return (x>>n)|(x<<(32-n));}
static inline void lx_vec_sha256rnds2(Cpu*c,int d,int sr,uint64_t sa){uint32_t s[4],w[4],k[4];
  lx_vec_get(c,d,0,16,(uint8_t*)s);lx_vec_get(c,sr,sa,16,(uint8_t*)w);lx_vec_get(c,0,0,16,(uint8_t*)k);
  uint32_t A=w[3],B=w[2],E=w[1],F=w[0],C=s[3],D=s[2],G=s[1],H=s[0];
  for(int i=0;i<2;i++){uint32_t t=((E&F)^(~E&G))+(lx_ror32(E,6)^lx_ror32(E,11)^lx_ror32(E,25))+k[i]+H;
    uint32_t u=t+((A&B)^(A&C)^(B&C))+(lx_ror32(A,2)^lx_ror32(A,13)^lx_ror32(A,22));
    H=G;G=F;F=E;E=t+D;D=C;C=B;B=A;A=u;}
  s[3]=A;s[2]=B;s[1]=E;s[0]=F;lx_vec_put(c,d,0,16,(const uint8_t*)s);}
static inline uint32_t lx_sha256_s0(uint32_t x){return lx_ror32(x,7)^lx_ror32(x,18)^(x>>3);}
static inline uint32_t lx_sha256_s1(uint32_t x){return lx_ror32(x,17)^lx_ror32(x,19)^(x>>10);}
static inline void lx_vec_sha256msg(Cpu*c,int d,int sr,uint64_t sa,int second){uint32_t s[4],w[4],z[4];
  lx_vec_get(c,d,0,16,(uint8_t*)s);lx_vec_get(c,sr,sa,16,(uint8_t*)w);
  if(second){z[0]=s[0]+lx_sha256_s1(w[2]);z[1]=s[1]+lx_sha256_s1(w[3]);z[2]=s[2]+lx_sha256_s1(z[0]);
    z[3]=s[3]+lx_sha256_s1(z[1]);}
  else{z[3]=s[3]+lx_sha256_s0(w[0]);z[2]=s[2]+lx_sha256_s0(s[3]);z[1]=s[1]+lx_sha256_s0(s[2]);
    z[0]=s[0]+lx_sha256_s0(s[1]);}
  lx_vec_put(c,d,0,16,(const uint8_t*)z);}
"#;
