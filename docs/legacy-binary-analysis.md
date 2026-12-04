# Legacy binary analysis

This page records facts recovered from the supplied 2027.01 Concar CB payload
and 2026.05 e-CONCAR PRO payload. The original executables were not run.

## Executables and symbols

`CTMENUW.exe` and `E-CONCAR.PRO.exe` are PE32/i386 files. Their visible import
tables contain only `kernel32!lstrcpy` and `comctl32!InitCommonControls`. Both
have no CLR runtime header or PE debug directory. Their executable sections
have blank or randomized names. CTMENUW's two-import layout matches the
Themida/WinLicense 1.XX–2.XX import-layout predicate in the current
[Detect It Easy NFD parity rule](https://github.com/horsicq/Detect-It-Easy/blob/master/db/PE/protector_NFD_parity_N-Z.8.sg#L538-L593).
Treat this as a signature match, not proof of the exact protector version or
the original build format. ILSpy 9.1.0.7988 reports
`PE file does not contain any managed metadata` for both executables.

The e-CONCAR payload also contains `E-CONCAR.PRO.pdb`. LLVM 21 reads it as a
managed PDB (`IMAGE_FILE_MACHINE_CEE`) with 117 build modules and source records
rooted under `RSCONCAR_CBNET/RSCONCAR/`. The records name VB source files and a
`.NETFramework,Version=v4.5` assembly-attributes file. That is strong evidence
that the PDB describes an e-CONCAR PRO build written in VB.NET for .NET 4.5.
The protected EXE has no debug directory, so the PDB cannot be matched to that
exact EXE by its CodeView identity. Treat the source catalog as a companion
build inventory, not proof of exact version identity.

The catalog contains 117 PDB module rows and 158 named source references across
107 distinct source paths; five PDB source slots are empty. It includes
the `frmCTMOVI*`, `frmCTTRI*`, `frmCTFOES*`, and `frmRECEP*` families, shared
modules such as `RSLIB02` and `LIBTRI01`, and the `T_eCTCOM` and `T_eCTTABL`
entities. It describes the e-CONCAR PRO module, not the separate `CTMENUW.exe`
accounting core. The latter has no accompanying PDB or readable managed
metadata in the supplied payload, so its VB6 status remains unconfirmed.

The PDB import records include `RSC4NET`, `Interop.Excel`,
`Microsoft.Office.Interop.Excel`, and `Microsoft.Vbe.Interop`. This confirms
those dependencies were part of the recorded e-CONCAR build. It does not show
which screens require Excel or Word at runtime.

## Recoverable managed libraries

ILSpy decompiled ten payload DLLs containing CLR metadata into 438 C# files.
`RSLIB2.dll` and `RSTYPECB.dll` have no managed metadata and were not
decompiled. The protected main EXE also has no managed metadata. The exact
assembly references and ILSpy results are listed in
[legacy-assemblies.csv](legacy-assemblies.csv).

The recovered `RSC4NET` wrapper exposes `openCB`, `openTable`, `closeTable`,
`createCB`, `selectCB`, `insertCB`, `updateCB`, `deleteCB`, and `selectComboCB`.
It imports `c4dll.dll` and calls CodeBase functions for DBF table and index
operations. These names establish the old storage boundary. Contable should
implement the required accounting behavior over its own CSV contracts rather
than keep this Windows DLL ABI.

The recovered `RS.SD.*` helpers show the e-CONCAR electronic-document check
more precisely. They validate that a SUNAT account has RUC, username, and
password, then call `billValidService` with issuer RUC, document type, series,
number, recipient document type and number, issue date, total amount, and
authorization number. The SOAP response status is returned to the caller.
`ENT_Comprobante.importeTotal` is a floating-point `double`; the Rust port
should parse and calculate money as decimal values. This reveals the legacy
request shape, not whether the endpoint or its rules still match current SUNAT
requirements.

## Porting use

The original module names are a useful checklist and naming reference. They do
not prove behavior parity. Map each source module to a Rust module only after
its behavior is backed by recovered code, a manual rule, or an observed result.
The source list is in [legacy-source-catalog.csv](legacy-source-catalog.csv).
Generated WinForms layout files can be replaced by the portable interface;
accounting behavior still needs a Rust implementation and a parity check.

The helper DLLs are decompiled under the supplied archive workspace for local
analysis. Their code is not copied into this repository. File hashes pin the
analyzed samples:

| Sample | SHA-256 |
| --- | --- |
| `CTMENUW.exe` | `26c1eba7a096bd904d67a378e53655ef4d9a7f251a49d43d518b720771a1a7de` |
| `E-CONCAR.PRO.exe` | `6b2c3dddd16c1c4022cb4939b59593414a8af8aacd2eea35f09e22cc26781501` |
| `E-CONCAR.PRO.pdb` | `8e4fff7a739dee3f3f8252e007ba2c09681165a35beb9ace35eca8af73200d7f` |

No original executable was executed. Static decompilation has not recovered
the main accounting core or the bodies of the PDB-listed e-CONCAR forms. Those
remain open reverse-engineering and porting work. The import layout and
protected sections do not expose enough code for source-level recovery from the
visible PE image; they do not establish whether the original core used VB6
P-Code or native code.
