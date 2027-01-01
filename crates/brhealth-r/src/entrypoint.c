/* Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
 * Licensed under the GNU Affero General Public License v3 (AGPLv3)
 * or a commercial license agreement directly with the author.
 */

/* Inicialização gerada pelo extendr; este arquivo só a liga ao carregamento do pacote */
void R_init_brhealth_extendr(void *dll);

void R_init_brhealth(void *dll) { R_init_brhealth_extendr(dll); }
