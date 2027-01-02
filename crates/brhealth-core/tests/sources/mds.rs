// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Bases do MDS.

use crate::common::*;

#[tokio::test]
async fn test_source_mds_cadunico() {
    let source = CadUnicoDataSource::new();
    let params = query(2023, None, &[]);
    let file = excerpt!("cadunico_202212.csv").to_vec();
    let batch = fetch(&source, &params, file, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 3);
    assert_eq!(
        row(
            &batch,
            0,
            "reference_period registered_families registered_people families_in_poverty low_income_families"
        ),
        "202301|7269|16661|5865|6117"
    );
    assert_rejects_garbage(&source, &params).await;
}
